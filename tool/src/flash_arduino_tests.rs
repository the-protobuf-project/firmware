//! Tests of `fw flash` and `fw watch` with an Arduino build, on fake programs: the
//! same stages, with esptool for the write. No port is opened.

use crate::call::Say;
use crate::fakes_arduino::Ax;
use crate::flash::{Hooks, flow};
use crate::fsx::R;
use crate::testutil::put;
use crate::watch::watch;
use std::fs;

/// Runs `fw flash` on the fake board.
fn flash(ax: &Ax, more: &[&str]) -> (R<i32>, Say) {
    let mut say = Say::new(false);
    let h = Hooks {
        dev: ax.fx.dev.clone(),
        now: &|| 1_800_000_000,
        confirm: &|_| None,
        gate: &|_| Ok(0),
    };
    let r = flow(&ax.fx.args("flash", more), None, &ax.env(), &h, &mut say);
    (r, say)
}

/// The arguments of the write for a build folder, with this dash in the options.
fn parts(ax: &Ax, dash: char) -> String {
    let o = ax.out("out").display().to_string();
    format!(
        "--flash{dash}mode dio --flash{dash}freq 80m --flash{dash}size 8MB 0x0 {o}/blink.ino.bootloader.bin 0x8000 {o}/blink.ino.partitions.bin 0xe000 {o}/boot_app0.bin 0x10000 {o}/blink.ino.bin"
    )
}

#[test]
fn the_stages_are_the_same_and_esptool_writes_the_four_parts() {
    let ax = Ax::new("fa-run");
    let p = ax.fx.port("cu.usbmodem1", true);
    let (r, say) = flash(&ax, &["--yes"]);
    assert_eq!(r, Ok(0), "{}", say.text());
    let calls: Vec<String> = ax
        .fx
        .calls()
        .into_iter()
        .filter(|c| c.starts_with("esptool") || c.starts_with("arduino-cli"))
        .collect();
    let order = [
        "esptool version",
        "arduino-cli compile",
        "flash_id",
        "get_security_info",
        "read_flash",
        "write_flash",
    ];
    assert_eq!(calls.len(), order.len(), "{calls:#?}");
    for (c, want) in calls.iter().zip(order) {
        assert!(c.contains(want), "{want}: {calls:#?}");
    }
    assert_eq!(
        calls[5],
        format!(
            "esptool --chip esp32s3 --port {p} -b 921600 write_flash {}",
            parts(&ax, '_')
        )
    );
    assert!(say.text().contains("Serial Monitor"), "{}", say.text());
}

#[test]
fn another_flash_size_stops_and_names_the_board_option() {
    let ax = Ax::new("fa-size");
    ax.fx.port("cu.usbmodem1", true);
    ax.fx.say(
        "flash_id.txt",
        &crate::fakes::flash_id("ESP32-S3 (QFN56) (revision v0.1)", "16MB"),
    );
    let (r, say) = flash(&ax, &["--yes"]);
    assert_eq!(r, Ok(1));
    assert!(
        say.text().contains("--arduino-options FlashSize="),
        "{}",
        say.text()
    );
    assert!(
        !ax.fx
            .calls()
            .iter()
            .any(|c| c.contains("write") || c.contains("read_flash"))
    );
}

#[test]
fn a_failed_write_names_the_backup() {
    let ax = Ax::new("fa-fail");
    ax.fx.say("writefail", "Writing 'x' at 0x00000000...\n");
    ax.fx.port("cu.usbmodem1", true);
    let (r, _) = flash(&ax, &["--yes"]);
    let e = r.expect_err("the fake esptool does not know the write");
    assert!(
        e.contains("Your backup of the flash before the write") && e.contains("write_flash 0 "),
        "{e}"
    );
}

#[test]
fn the_dry_run_shows_the_parts_of_the_last_build_and_runs_nothing() {
    let ax = Ax::new("fa-dry");
    ax.fx.say("version.txt", "esptool v5.3.0\n5.3.0\n");
    ax.fx.port("cu.usbmodem1", true);
    let (r, say) = flash(&ax, &["--dry-run"]);
    assert_eq!(r, Ok(0));
    assert!(
        say.text().contains("run `fw build` first to see them here"),
        "{}",
        say.text()
    );
    ax.built();
    let before = ax.fx.calls().len();
    let (r, say) = flash(&ax, &["--dry-run"]);
    assert_eq!(r, Ok(0));
    let t = say.text();
    assert!(
        t.contains(&format!("write-flash {}", parts(&ax, '-'))),
        "{t}"
    );
    assert!(
        t.contains("arduino-cli compile") && t.contains("read-flash") && !t.contains("idf.py"),
        "{t}"
    );
    assert_eq!(
        ax.fx.calls().len(),
        before + 1,
        "only the version of esptool was asked"
    );
}

#[test]
fn flash_args_that_do_not_fit_are_refused_before_the_board_is_asked() {
    for (bad, want) in [
        ("0x0 ../x.bin", "not understood"),
        ("0x0 /etc/x.bin", "not understood"),
        ("0x10 blink.ino.bin", "does not fit"),
        ("0x7ff000 big.bin", "does not fit"),
        ("--encrypt x", "not understood"),
    ] {
        let ax = Ax::new("fa-args");
        ax.fx.port("cu.usbmodem1", true);
        ax.built();
        let f = ax.out("out/flash_args");
        let t = fs::read_to_string(&f).expect("read");
        fs::write(ax.out("out/big.bin"), vec![0u8; 0x2000]).expect("write");
        put(&f, &format!("{t}{bad}\n"));
        let e = crate::arduino_image::Image::read(&ax.out("out"), "blink").expect_err(bad);
        assert!(e.contains(want), "{bad}: {e}");
    }
}

#[test]
fn watch_says_where_the_console_is() {
    let ax = Ax::new("fa-watch");
    let ask = |more: &[&str]| {
        let a = ax.fx.args("watch", more);
        watch(&a, None, &ax.env(), &ax.fx.dev, &mut Say::new(false))
    };
    for more in [&[][..], &["--dry-run"][..]] {
        let e = ask(more).expect_err("no watch for Arduino");
        assert!(e.contains("Serial Monitor of the Arduino IDE"), "{e}");
    }
    ax.built();
    assert!(
        ask(&[])
            .expect_err("the same with a build")
            .contains("UART0")
    );
}
