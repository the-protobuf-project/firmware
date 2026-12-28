//! Tests of the stages of `fw flash` that go on: the save, the write, the happy
//! path with its order of commands, the spelling by version, and `--dry-run`.

use crate::fakes::Fx;
use crate::flash_fx::{flash, one_board};
use crate::testutil::put;
use std::fs;
use std::os::unix::fs::PermissionsExt;

#[test]
fn a_short_save_stops_before_the_write_and_names_the_file() {
    let (fx, _) = one_board("f-short");
    fx.say("readsize", "1000");
    let (r, _) = flash(&fx, &["--yes"], Some(true));
    let e = r.expect_err("short save");
    assert!(
        e.contains("short") && e.contains("1000 bytes") && e.contains("20010909-014640.bin"),
        "{e}"
    );
    assert!(
        fx.calls().iter().all(|c| !c.contains(" write_flash")),
        "no write"
    );
}

#[test]
fn a_failed_write_says_where_the_backup_is_and_how_to_put_it_back() {
    let (fx, p) = one_board("f-write");
    fx.say("writefail", "Flash will be ...\n");
    let (r, _) = flash(&fx, &["--yes"], Some(true));
    let e = r.expect_err("write fails");
    let backup = fx
        .project
        .join("build/backup/7cdfa1001122-20010909-014640.bin");
    assert!(e.contains(&backup.display().to_string()), "{e}");
    assert!(
        e.contains(&format!("--port {p} write_flash 0 {}", backup.display())),
        "{e}"
    );
    assert_eq!(
        fs::metadata(&backup).expect("backup").len(),
        8 << 20,
        "the backup is whole"
    );
}

#[test]
fn the_happy_path_runs_the_stages_in_order() {
    let (fx, p) = one_board("f-happy");
    let (r, say) = flash(&fx, &["--yes"], None);
    assert_eq!(r, Ok(0), "{}", say.text());
    let backup = fx
        .project
        .join("build/backup/7cdfa1001122-20010909-014640.bin");
    let want = [
        "esptool version".to_owned(),
        "cmake -G Ninja".into(),
        "cmake --build".into(),
        "size ".into(),
        format!("esptool --port {p} flash_id"),
        format!("esptool --port {p} get_security_info"),
        format!(
            "esptool --port {p} -b 921600 read_flash 0 8388608 {}",
            backup.display()
        ),
        format!("esptool --chip esp32s3 --port {p} -b 921600 write_flash "),
    ];
    let calls = fx.calls();
    assert_eq!(calls.len(), want.len(), "{calls:?}");
    for (got, w) in calls.iter().zip(&want) {
        assert!(got.starts_with(w), "{got} should start with {w}");
    }
    let o = fx
        .project
        .join("build/esp32s3-esp-idf")
        .display()
        .to_string();
    let parts = format!(
        "write_flash --flash_mode dio --flash_freq 80m --flash_size 8MB 0x0 {o}/bootloader/bootloader.bin 0x8000 {o}/partition_table/partition-table.bin 0x10000 {o}/blink.bin"
    );
    assert!(calls[7].ends_with(&parts), "{}", calls[7]);
    assert!(
        calls[2].contains("--target all"),
        "the write needs the image"
    );
    assert_eq!(
        fs::metadata(&backup).expect("backup").permissions().mode() & 0o777,
        0o600
    );
    let t = say.text();
    assert!(
        t.contains("chip")
            && t.contains("ESP32-S3 (QFN56) (revision v0.1)")
            && t.contains("secret"),
        "{t}"
    );
    assert!(
        t.contains(&format!(
            "fw watch --project {} --port {p}",
            fx.project.display()
        )),
        "how to watch: {t}"
    );
    assert!(t.contains("stage 10 of 10"), "{t}");
}

#[test]
fn commands_are_spelled_for_the_esptool_version_found() {
    let (fx, p) = one_board("f-v5");
    fx.say("version.txt", "esptool v5.7.0\n5.7.0\n");
    assert_eq!(flash(&fx, &["--yes"], None).0, Ok(0));
    let c = fx.calls().join("\n");
    for w in [
        "flash-id",
        "get-security-info",
        "read-flash",
        "write-flash --flash-mode",
    ] {
        assert!(c.contains(w), "{w}: {c}");
    }
    assert!(!c.contains("flash_id") && !c.contains("read_flash") && c.contains(&p));
    let (fx, _) = one_board("f-v6");
    fx.say("version.txt", "esptool v6.0.0\n6.0.0\n");
    let e = flash(&fx, &["--yes"], None).0.expect_err("unknown version");
    assert!(e.contains("6.x is not known"), "{e}");
    assert_eq!(fx.calls().len(), 1, "only `version` ran");
}

#[test]
fn dry_run_prints_every_command_and_runs_none_that_touches_a_board() {
    let (fx, p) = one_board("f-dry");
    let (r, say) = flash(&fx, &["--dry-run"], None);
    assert_eq!(r, Ok(0), "{}", say.text());
    assert_eq!(
        fx.calls(),
        ["esptool version"],
        "the one program that ran; it opens no port"
    );
    assert!(
        !fx.project.join("build").exists(),
        "nothing was built or saved"
    );
    let t = say.text();
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s} in {t}"));
    let order = [
        at("stage 1 of 10"),
        at("configure the ESP-IDF project"),
        at("--target all"),
        at(&format!("--port {p} flash_id")),
        at("get_security_info"),
        at("read_flash"),
        at("stage 7 of 10"),
        at("one esptool write"),
        at("stage 9 of 10"),
        at("stage 10 of 10"),
    ];
    assert!(
        order.windows(2).all(|w| w[0] < w[1]),
        "stages in order: {order:?}"
    );
    assert!(t.contains("touches the board: NOT RUN"), "{t}");
    assert!(
        t.contains("why: save the whole flash before the write"),
        "{t}"
    );
}

#[test]
fn dry_run_of_the_real_pin_unknown_file_is_refused_like_a_real_run() {
    let fx = Fx::new("f-dry-refused");
    let y = fs::read_to_string(fx.project.join("firmware.yaml")).expect("read");
    put(
        &fx.project.join("firmware.yaml"),
        &y.replace("pin: 2", "pin: unknown"),
    );
    let (r, say) = flash(&fx, &["--dry-run"], None);
    assert_eq!(r, Ok(1));
    assert!(say.text().contains("wiring.led.pin"), "{}", say.text());
}
