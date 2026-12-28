//! Tests of the look before the write: a flash that would lose the owner and the
//! settings of the board stops. Fake programs and a fake flash; no port is opened.

use crate::call::Say;
use crate::fakes::Fx;
use crate::fakes_arduino::Ax;
use crate::fakes_flash::{ARDUINO, IDF, Row, board, flash_of};
use crate::flash::{Hooks, flow};
use crate::flash_fx::{flash, one_board};
use crate::fsx::R;
use std::cell::RefCell;

/// The option that names the loss.
const LOSE: &str = "--lose-owner-and-settings";

/// Runs `fw flash` of an Arduino build; the questions asked go into the list, and are answered with yes.
pub fn arduino(ax: &Ax, more: &[&str], asked: &RefCell<Vec<String>>) -> (R<i32>, Say) {
    let mut say = Say::new(false);
    let h = Hooks {
        dev: ax.fx.dev.clone(),
        now: &|| 1_800_000_000,
        confirm: &|q| {
            asked.borrow_mut().push(q.to_owned());
            Some(true)
        },
        gate: &|_| Ok(0),
    };
    let r = flow(&ax.fx.args("flash", more), None, &ax.env(), &h, &mut say);
    (r, say)
}

/// An Arduino project, and a board with this table and an owner.
pub fn ax(rows: &[Row], owned: bool) -> Ax {
    let ax = Ax::new("fk");
    ax.fx.port("cu.usbmodem1", true);
    ax.fx.say("writeok", "");
    board(&ax.fx, &flash_of(rows, owned));
    ax
}

/// True when the log has a write.
fn wrote(fx: &Fx) -> bool {
    fx.calls()
        .iter()
        .any(|c| c.contains(" write") || c.starts_with("python"))
}

#[test]
fn arduino_over_an_owned_esp_idf_board_stops_and_says_what_to_do() {
    let ax = ax(IDF, true);
    let (r, say) = arduino(&ax, &["--yes"], &RefCell::default());
    let t = say.text();
    assert_eq!(r, Ok(1), "{t}");
    assert!(!wrote(&ax.fx), "{:?}", ax.fx.calls());
    for w in [
        "nothing was written",
        "what this board has stored (nvs) will be lost",
        "On a device made with fw this is its owner and its settings; on another board it is what its program stored",
        "also empties `nvs` at 0x9000 to 0xdfff",
        "0x9000 to 0xefff",
        "0x9000 to 0xdfff",
        "To keep it:",
        LOSE,
        "build/backup/",
    ] {
        assert!(t.contains(w), "{w}: {t}");
    }
}

#[test]
fn esp_idf_over_an_owned_arduino_board_stops_too() {
    let (fx, _) = one_board("fk-idf");
    board(&fx, &flash_of(ARDUINO, true));
    let (r, say) = flash(&fx, &["--yes"], None);
    assert_eq!(r, Ok(1), "{}", say.text());
    assert!(!wrote(&fx) && say.text().contains(LOSE), "{}", say.text());
}

#[test]
fn the_same_place_or_an_empty_nvs_goes_on() {
    for (rows, owned) in [(ARDUINO, true), (IDF, false)] {
        let ax = ax(rows, owned);
        let (r, say) = arduino(&ax, &["--yes"], &RefCell::default());
        assert_eq!(r, Ok(0), "{}", say.text());
        assert!(wrote(&ax.fx));
    }
    let (fx, _) = one_board("fk-same");
    board(&fx, &flash_of(IDF, true));
    assert_eq!(flash(&fx, &["--yes"], None).0, Ok(0));
}

#[test]
fn going_on_needs_the_option_and_the_answer() {
    let ax = ax(IDF, true);
    let asked = RefCell::default();
    let (r, _) = arduino(&ax, &[], &asked);
    assert_eq!(r, Ok(1), "the usual yes is not enough");
    assert_eq!(asked.take(), ["Write? [y/N] "]);
    let (r, say) = {
        let (fx, _) = one_board("fk-no");
        board(&fx, &flash_of(ARDUINO, true));
        flash(&fx, &[LOSE], Some(false))
    };
    assert_eq!(r, Ok(1), "the option is not an answer: {}", say.text());
    let ax = self::ax(IDF, true);
    let (r, say) = arduino(&ax, &[LOSE], &asked);
    assert_eq!(r, Ok(0), "{}", say.text());
    assert_eq!(
        asked.take(),
        [
            "Write? [y/N] ",
            "Write, empty `nvs` at 0x9000 to 0xdfff and lose that data? [y/N] "
        ]
    );
    assert!(wrote(&ax.fx));
}

#[test]
fn a_table_that_cannot_be_read_counts_as_another_one() {
    let good = flash_of(ARDUINO, true);
    for (at, byte) in [(0x8000, 0), (0x8020, 0xAB), (0x8009, 0x90), (0x8BFF, 0)] {
        let mut f = good.clone();
        f[at] = byte;
        let ax = ax(ARDUINO, true);
        board(&ax.fx, &f);
        let (r, say) = arduino(&ax, &["--yes"], &RefCell::default());
        assert_eq!(r, Ok(1), "{at:#x}: {}", say.text());
        assert!(say.text().contains("cannot be read"), "{}", say.text());
    }
}

#[test]
fn a_part_of_the_image_inside_the_nvs_of_the_board_stops() {
    let mut own = ARDUINO.to_vec();
    own.push((1, 2, 0x29_0000, 0x3000, "nvs2"));
    let mut f = flash_of(&own, true);
    f[0x29_0000] = 0;
    let plan = |at: u64, end: u64| crate::flash_keep::Plan {
        table: crate::partitions::Table::parse(&crate::fakes_flash::table(&own), 8 << 20),
        parts: vec![(at, end, "blink.bin".into())],
    };
    let loss = |at, end| crate::flash_keep::loss(&f, &plan(at, end));
    assert_eq!(loss(0x1_0000, 0x29_0000), None, "it ends before");
    for (at, end) in [(0x1_0000, 0x29_1000), (0x29_2000, 0x29_3000), (0, 0x9001)] {
        let why = loss(at, end).expect("over nvs");
        assert!(why.contains("writes `blink.bin`"), "{why}");
    }
}

#[test]
fn the_dry_run_says_it() {
    let ax = ax(IDF, true);
    ax.built();
    let (r, say) = arduino(&ax, &["--dry-run"], &RefCell::default());
    let t = say.text();
    assert_eq!(r, Ok(0), "{t}");
    for w in [
        "the data will be lost",
        LOSE,
        "This build has: `nvs` at 0x9000 to 0xdfff",
    ] {
        assert!(t.contains(w), "{w}: {t}");
    }
    let (_, say) = arduino(&ax, &["--dry-run", LOSE], &RefCell::default());
    assert!(
        say.text().contains("is given: it goes on"),
        "{}",
        say.text()
    );
}
