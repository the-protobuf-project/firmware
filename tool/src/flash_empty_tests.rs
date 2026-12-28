//! Tests of the emptying of nvs, and of the whole list of esptool's calls of a run
//! with it: one new write, only with the option, after the save. No port is opened.

use crate::fakes::Fx;
use crate::fakes_flash::{ARDUINO, IDF, board, flash_of};
use crate::flash_empty::Empty;
use crate::flash_fx::{flash, one_board};
use crate::flash_keep_tests::{arduino, ax};
use crate::partitions::Table;
use std::cell::RefCell;
use std::fs;
use std::path::Path;

/// The option that names the loss.
const LOSE: &str = "--lose-owner-and-settings";

/// The calls that touch the board, in order.
fn touched(fx: &Fx) -> Vec<String> {
    let all = fx.calls().into_iter();
    all.filter(|c| (c.starts_with("esptool") && !c.contains(" version")) || c.contains("idf.py"))
        .collect()
}

/// Checks the calls: the three reads, then the writes, each with these words.
fn after_the_save(fx: &Fx, writes: &[&str]) -> Vec<String> {
    let calls = touched(fx);
    let want = [&["flash_id", "get_security_info", "read_flash"], writes].concat();
    assert_eq!(calls.len(), want.len(), "{calls:#?}");
    for (c, w) in calls.iter().zip(want) {
        assert!(
            c.replace('-', "_").contains(&w.replace('-', "_")),
            "{w}: {c}"
        );
    }
    calls[3..].to_vec()
}

/// The file is the partition: this many bytes of 0xFF.
fn all_ff(file: &Path, size: usize) {
    assert_eq!(fs::read(file).expect("the file"), vec![0xFF; size]);
}

#[test]
fn arduino_empties_its_nvs_as_one_more_part_of_the_same_write() {
    let ax = ax(IDF, true);
    let (r, say) = arduino(&ax, &["--yes", LOSE], &RefCell::default());
    assert_eq!(r, Ok(0), "{}", say.text());
    let w = after_the_save(&ax.fx, &["write_flash"]);
    let file = ax.out("nvs-empty.bin");
    let o = ax.out("out").display().to_string();
    let want = format!(
        " 0x0 {o}/blink.ino.bootloader.bin 0x8000 {o}/blink.ino.partitions.bin 0x9000 {} 0xe000 {o}/boot_app0.bin 0x10000 {o}/blink.ino.bin",
        file.display()
    );
    assert!(w[0].ends_with(&want), "{}", w[0]);
    all_ff(&file, 0x5000);
    let t = say.text();
    assert!(
        t.contains("`nvs` at 0x9000 to 0xdfff of this build was emptied"),
        "{t}"
    );
}

#[test]
fn esp_idf_empties_its_nvs_as_one_more_part_of_the_same_write_too() {
    for (version, word, dash) in [
        ("4.11.0", "write_flash", '_'),
        ("5.7.0", "write-flash", '-'),
    ] {
        let (fx, p) = one_board("fe-idf");
        fx.say("version.txt", &format!("esptool v{version}\n{version}\n"));
        board(&fx, &flash_of(ARDUINO, true));
        let (r, say) = flash(&fx, &["--yes", LOSE], None);
        assert_eq!(r, Ok(0), "{}", say.text());
        let w = after_the_save(&fx, &["write_flash"]);
        let file = fx.project.join("build/esp32s3-esp-idf/nvs-empty.bin");
        let o = fx
            .project
            .join("build/esp32s3-esp-idf")
            .display()
            .to_string();
        assert_eq!(
            w[0],
            format!(
                "esptool --chip esp32s3 --port {p} -b 921600 {word} --flash{dash}mode dio --flash{dash}freq 80m --flash{dash}size 8MB 0x0 {o}/bootloader/bootloader.bin 0x8000 {o}/partition_table/partition-table.bin 0x9000 {o}/nvs-empty.bin 0x10000 {o}/blink.bin"
            )
        );
        all_ff(&file, 0x6000);
    }
}

#[test]
fn nvs_is_never_emptied_without_a_difference_the_option_and_a_yes() {
    let none = |fx: &Fx| {
        assert!(
            !fx.calls().iter().any(|c| c.contains("nvs-empty")),
            "{:?}",
            fx.calls()
        );
    };
    for (rows, owned) in [(ARDUINO, true), (IDF, false)] {
        let ax = ax(rows, owned);
        let (r, _) = arduino(&ax, &["--yes", LOSE], &RefCell::default());
        assert_eq!(r, Ok(0));
        after_the_save(&ax.fx, &["write_flash"]);
        none(&ax.fx);
        assert!(!ax.out("nvs-empty.bin").exists());
    }
    for (more, answer) in [(&["--yes"][..], None), (&[LOSE][..], Some(false))] {
        let (fx, _) = one_board("fe-no");
        board(&fx, &flash_of(ARDUINO, true));
        assert_eq!(flash(&fx, more, answer).0, Ok(1));
        none(&fx);
    }
}

#[test]
fn a_failed_write_with_the_emptying_names_the_backup() {
    let (fx, _) = one_board("fe-fail");
    fx.say("writefail", "Writing 'x' at 0x00000000...\n");
    board(&fx, &flash_of(ARDUINO, true));
    let e = flash(&fx, &["--yes", LOSE], None)
        .0
        .expect_err("the write fails");
    after_the_save(&fx, &["write_flash"]);
    assert!(
        e.contains("Your backup of the flash before the write"),
        "{e}"
    );
}

#[test]
fn the_place_is_that_of_the_partition_nvs_of_the_build() {
    let own = [
        (1, 2, 0x9000, 0x3000, "more"),
        (1, 2, 0x2_0000, 0x4000, "nvs"),
        (0, 0, 0x3_0000, 0x10_0000, "factory"),
    ];
    let of = |rows| {
        let t = Table::parse(&crate::fakes_flash::table(rows), 8 << 20).expect("parses");
        Empty::of(&t, Path::new("o")).map(|e| (e.at, e.size))
    };
    assert_eq!(of(&own), Some((0x2_0000, 0x4000)));
    assert_eq!(of(&own[..1]), Some((0x9000, 0x3000)));
    assert_eq!(of(&own[2..]), None);
}

#[test]
fn the_dry_run_shows_the_emptying_with_the_option_only() {
    let ax = ax(IDF, true);
    ax.built();
    for (more, shown) in [
        (&["--dry-run"][..], false),
        (&["--dry-run", LOSE][..], true),
    ] {
        let (r, say) = arduino(&ax, more, &RefCell::default());
        let t = say.text();
        assert_eq!(r, Ok(0), "{t}");
        assert!(t.contains("empties the nvs of this build"), "{t}");
        assert_eq!(t.contains("20480 bytes of 0xFF"), shown, "{t}");
        assert_eq!(t.contains("nvs-empty.bin 0xe000 "), shown, "{t}");
    }
    assert!(!ax.out("nvs-empty.bin").exists(), "it writes nothing");
}
