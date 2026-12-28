//! Tests of the places of an Arduino image, and of a build folder that is not a
//! folder of its own: a link, or a file with a second name.

use crate::arduino_image::Image;
use crate::fakes_arduino::Ax;
use crate::fakes_flash::{ARDUINO, Row, table};
use crate::testutil::put;
use std::fs;
use std::os::unix::fs::symlink;

/// A change of the text of flash_args.
type Change<'a> = &'a dyn Fn(&str) -> String;

/// Changes flash_args of a good build, and reads it.
fn read(change: Change) -> Result<Image, String> {
    let ax = Ax::new("ap-args");
    ax.built();
    let f = ax.out("out/flash_args");
    put(&f, &change(&fs::read_to_string(&f).expect("read")));
    fs::write(ax.out("out/more.bin"), "x").expect("write");
    Image::read(&ax.out("out"), "blink")
}

/// Builds with this partition table; the error, if any.
fn with(rows: &[Row], app: usize) -> Result<(), String> {
    let ax = Ax::new("ap-table");
    ax.built();
    fs::write(ax.out("out/blink.ino.partitions.bin"), table(rows)).expect("write");
    fs::write(ax.out("out/blink.ino.bin"), vec![1; app]).expect("write");
    Image::read(&ax.out("out"), "blink").map(|_| ())
}

#[test]
fn every_file_must_be_at_the_place_of_the_table() {
    assert!(read(&|t| t.to_owned()).is_ok());
    let swap = |t: &str| {
        t.replace("0x8000 ", "0xX ")
            .replace("0x10000 ", "0x8000 ")
            .replace("0xX ", "0x10000 ")
    };
    let bad: [(Change, &str); 5] = [
        (
            &swap,
            "`blink.ino.partitions.bin` is not at its place 0x8000",
        ),
        (
            &|t| t.replace("0xe000 ", "0xd000 "),
            "`boot_app0.bin` is not at its place 0xe000",
        ),
        (
            &|t| t.replace("0x10000 ", "0x150000 "),
            "`blink.ino.bin` is not at its place 0x10000",
        ),
        (
            &|t| t.replace("0x0 ", "0x1000 "),
            "`blink.ino.bootloader.bin` is not at its place 0x0",
        ),
        (
            &|t| format!("{t}0x9000 more.bin\n"),
            "more than the four files",
        ),
    ];
    for (change, want) in bad {
        let e = read(change).expect_err(want);
        assert!(e.contains(want), "{want}: {e}");
    }
}

#[test]
fn the_table_of_the_build_says_where_and_how_much() {
    assert_eq!(with(ARDUINO, 0x14_0000), Ok(()));
    let e = with(ARDUINO, 0x14_0001).expect_err("too big for app0");
    assert!(e.contains("its place at 0x10000 has 1310720"), "{e}");
    let mut own = ARDUINO.to_vec();
    own[1].2 = 0xC000;
    own[0].3 = 0x3000;
    let e = with(&own, 1).expect_err("otadata of its own");
    assert!(e.contains("not at its place 0xc000"), "{e}");
    let e = with(&[ARDUINO[0], ARDUINO[2]], 1).expect_err("no otadata");
    assert!(e.contains("no otadata"), "{e}");
    let one = (0, 0, 0x1_0000, 0x3E_0000, "app0");
    assert_eq!(with(&[ARDUINO[0], ARDUINO[1], one], 0x20_0000), Ok(()));
    let e = with(&[(1, 2, 0x8000, 0x5000, "nvs"), ARDUINO[1], one], 1).expect_err("inside");
    assert!(e.contains("inside the partition table"), "{e}");
}

#[test]
fn a_build_folder_that_is_a_link_is_refused_and_what_it_names_stays() {
    for link in ["build", "build/esp32s3-arduino"] {
        let ax = Ax::new("ap-link");
        let far = ax.at("far");
        for f in ["libraries/mine.txt", "esp32s3-arduino/libraries/mine.txt"] {
            put(&far.join(f), "mine");
        }
        fs::create_dir_all(ax.fx.project.join(link).parent().expect("parent")).expect("dir");
        symlink(&far, ax.fx.project.join(link)).expect("link");
        let e = ax.refused(&[]);
        assert!(e.contains(&format!("{link}` is a link")), "{e}");
        for f in ["libraries/mine.txt", "esp32s3-arduino/libraries/mine.txt"] {
            assert_eq!(
                fs::read_to_string(far.join(f)).expect("still there"),
                "mine"
            );
        }
    }
}

#[test]
fn a_hard_link_is_replaced_and_never_written_through() {
    let ax = Ax::new("ap-hard");
    ax.built();
    let far = ax.at("precious.txt");
    for f in ["blink/build_opt.h", "arduino-cli.yaml", "fw-build.json"] {
        put(&far, "mine");
        let p = ax.out(f);
        fs::remove_file(&p).expect("remove");
        fs::hard_link(&far, &p).expect("hard link");
        ax.built();
        assert_eq!(fs::read_to_string(&far).expect("read"), "mine", "{f}");
        assert_ne!(fs::read_to_string(&p).expect("read"), "mine", "{f}");
        fs::remove_file(&far).expect("remove");
    }
}
