//! Tests of the image of ESP-IDF: flash_args held against the build's own partition
//! table, its chip and its flash size. Fake programs; nothing is written.

use crate::build::make;
use crate::call::Say;
use crate::fakes::Fx;
use crate::fakes_flash::{ARDUINO, IDF, Row, table};
use crate::flash_fx::{flash, one_board};
use crate::idf_image::read;
use crate::testutil::put;
use std::fs;
use std::path::PathBuf;

/// Builds the project with its image; the build folder.
fn built(fx: &Fx) -> PathBuf {
    let a = fx.args("build", &["--image"]);
    let made = make(&a, None, &fx.env(), &|_| Ok(0), true, &mut Say::new(false));
    assert!(made.is_ok());
    fx.project.join("build/esp32s3-esp-idf")
}

/// Changes a text file of a good build and reads the image; the error, or the places.
fn with(file: &str, change: &dyn Fn(&str) -> String) -> Result<Vec<u64>, String> {
    let fx = Fx::new("ii");
    let out = built(&fx);
    let t = fs::read_to_string(out.join(file)).expect("read");
    put(&out.join(file), &change(&t));
    put(&out.join("more.bin"), "x");
    read(&out).map(|i| i.parts.iter().map(|p| p.0).collect())
}

/// Builds with this table and these further lines of flash_args; an application of so many bytes.
fn table_of(rows: &[Row], more: &str, app: usize) -> Result<Vec<u64>, String> {
    let fx = Fx::new("ii-t");
    fs::write(fx.bin.join("table.bin"), table(rows)).expect("table");
    let out = built(&fx);
    let f = out.join("flash_args");
    let t = fs::read_to_string(&f).expect("read");
    put(&f, &format!("{t}{more}"));
    fs::write(out.join("ota_data_initial.bin"), [0xFF; 0x2000]).expect("ota");
    fs::write(out.join("blink.bin"), vec![1; app]).expect("app");
    read(&out).map(|i| i.parts.iter().map(|p| p.0).collect())
}

#[test]
fn every_file_must_be_at_its_place_and_nothing_else() {
    let good = Ok(vec![0, 0x8000, 0x1_0000]);
    assert_eq!(with("flash_args", &|t| t.to_owned()), good);
    let swap = |t: &str| {
        t.replace("0x8000 ", "0xX ")
            .replace("0x10000 ", "0x8000 ")
            .replace("0xX ", "0x10000 ")
    };
    let bad: [(Change, &str); 8] = [
        (&swap, "partition-table.bin` is not at its place 0x8000"),
        (
            &|t| t.replace("0x10000 ", "0x20000 "),
            "`blink.bin` is not at its place 0x10000",
        ),
        (
            &|t| t.replace("0x0 ", "0x1000 "),
            "bootloader.bin` is not at its place 0x0",
        ),
        (
            &|t| format!("{t}0x9000 more.bin\n"),
            "more than the three files",
        ),
        (
            &|t| t.replace("0x10000 blink.bin", "0x10000 more.bin"),
            "`blink.bin` is not in it",
        ),
        (
            &|t| t.replace("blink.bin", "../blink.bin"),
            "not understood",
        ),
        (&|t| format!("--encrypt {t}"), "not understood"),
        (
            &|t| t.replace("8MB", "4MB"),
            "its flash size is 4MB, and the build is for 8MB",
        ),
    ];
    for (change, want) in bad {
        let e = with("flash_args", change).expect_err(want);
        assert!(e.contains(want), "{want}: {e}");
    }
}

/// A change of a text.
type Change<'a> = &'a dyn Fn(&str) -> String;

#[test]
fn the_chip_and_the_name_are_those_of_the_build() {
    let e = with("fw-build.json", &|t| {
        t.replace("\"chip\": \"esp32s3\"", "\"chip\": \"esp32c3\"")
    });
    assert!(
        e.expect_err("chip")
            .contains("the chip `esp32c3`, not esp32s3")
    );
    let e = with("project_description.json", &|t| t.replace("blink", "other"));
    assert!(e.expect_err("name").contains("`other.bin` is not in it"));
}

#[test]
fn the_table_of_the_build_says_where_and_how_much() {
    assert!(table_of(IDF, "", 0x10_0000).is_ok());
    let e = table_of(IDF, "", 0x10_0001).expect_err("too large");
    assert!(e.contains("its place at 0x10000 has 1048576"), "{e}");
    let note = "0xe000 ota_data_initial.bin\n";
    assert_eq!(
        table_of(ARDUINO, note, 1),
        Ok(vec![0, 0x8000, 0xE000, 0x1_0000])
    );
    let e = table_of(ARDUINO, "", 1).expect_err("otadata without its file");
    assert!(
        e.contains("`ota_data_initial.bin` is not at its place 0xe000"),
        "{e}"
    );
    let e = table_of(ARDUINO, "0xd000 ota_data_initial.bin\n", 1).expect_err("in nvs");
    assert!(e.contains("not at its place 0xe000"), "{e}");
    let e = table_of(IDF, note, 1).expect_err("no otadata in the table");
    assert!(e.contains("more than the three files"), "{e}");
    // With both, ESP-IDF's boot loader starts the factory application first.
    let mut both = ARDUINO.to_vec();
    both.push((0, 0, 0x29_0000, 0x10_0000, "factory"));
    let e = table_of(&both, note, 1).expect_err("the application is in ota_0");
    assert!(
        e.contains("`blink.bin` is not at its place 0x290000"),
        "{e}"
    );
}

#[test]
fn an_image_that_is_not_as_expected_stops_before_the_board_is_asked() {
    let (fx, _) = one_board("ii-early");
    fs::write(fx.bin.join("table.bin"), table(ARDUINO)).expect("table");
    let e = flash(&fx, &["--yes"], None).0.expect_err("no otadata file");
    assert!(e.contains("ota_data_initial.bin"), "{e}");
    assert!(
        !fx.calls().iter().any(|c| c.contains("--port")),
        "{:?}",
        fx.calls()
    );
}
