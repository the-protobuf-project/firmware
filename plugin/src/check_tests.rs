//! Tests of the build checks: one test for each message, and the two real files.

use crate::check::{Rules, check};
use crate::read::read;

/// A valid file, the blink wiring with a test pin.
const BASE: &str = "firmware: v1\nname: blink\nproto: p.proto\nbuild:\n  board: esp32s3\n  framework: esp-idf\n  transports: [serial]\nwiring:\n  led:\n    part: output\n    pin: 2\n    safe: off\n";

/// Checks text and returns the error texts.
fn run(text: &str, rules: &Rules) -> Vec<String> {
    let w = read("f.yaml", text).unwrap_or_else(|e| panic!("{e}"));
    check(&w, rules).iter().map(ToString::to_string).collect()
}

/// Checks BASE with from replaced by to, in a development build.
fn with(from: &str, to: &str) -> Vec<String> {
    assert!(BASE.contains(from), "{from} is not in BASE");
    run(&BASE.replacen(from, to, 1), &Rules::default())
}

/// Checks BASE with more text at the end, in a release build.
fn release(more: &str) -> Vec<String> {
    run(
        &format!("{BASE}{more}"),
        &Rules {
            release: true,
            runtime: None,
        },
    )
}

/// Reads one of the real files of the firmware repository.
fn real(name: &str, rules: &Rules) -> Vec<String> {
    let path = format!(
        "{}/../examples/{name}/firmware.yaml",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let w =
        read(&format!("examples/{name}/firmware.yaml"), &text).unwrap_or_else(|e| panic!("{e}"));
    check(&w, rules).iter().map(ToString::to_string).collect()
}

#[test]
fn a_good_wiring_has_no_error() {
    assert!(run(BASE, &Rules::default()).is_empty());
}

#[test]
fn refuses_a_pin_that_is_unknown_or_missing() {
    let want = "f.yaml:11: wiring.led.pin is not set. Look up the pin of this part on your board and write its GPIO number here.";
    assert_eq!(with("pin: 2", "pin: unknown"), [want]);
    assert_eq!(
        with("    pin: 2\n", ""),
        [want.replace("f.yaml:11", "f.yaml:9")]
    );
}

#[test]
fn refuses_a_pin_used_twice() {
    let text = format!("{BASE}  lamp:\n    part: output\n    pin: 2\n    safe: off\n");
    assert_eq!(
        run(&text, &Rules::default()),
        [
            "f.yaml:15: wiring.lamp.pin is pin 2, and part `led` already uses it. Give each part its own pin."
        ]
    );
}

#[test]
fn refuses_an_output_with_no_safe_value() {
    let e = with("    safe: off\n", "");
    assert!(
        e[0].starts_with("f.yaml:9: wiring.led is an output with no safe value. Add `safe: off`"),
        "{e:?}"
    );
}

#[test]
fn refuses_needs_link_without_a_hold_time_or_a_pull() {
    let e = with("safe: off", "safe: off\n    needs_link: true");
    assert_eq!(e.len(), 2);
    assert!(
        e[0].starts_with("f.yaml:13: wiring.led.needs_link is true but max_hold_ms is not set.")
    );
    assert!(
        e[1].starts_with("f.yaml:13: wiring.led.needs_link is true but external_pull is not set.")
    );
}

#[test]
fn a_hold_time_is_above_zero_and_for_an_output_only() {
    let zero = BASE.replacen("safe: off", "safe: off\n    max_hold_ms: 0", 1);
    let e = read("f.yaml", &zero).expect_err("0 would be no limit");
    assert!(e.to_string().contains("above 0"), "{e}");
    assert!(with("safe: off", "safe: off\n    max_hold_ms: 1").is_empty());
    let e = with(
        "part: output\n    pin: 2\n    safe: off",
        "part: button\n    pin: 2\n    max_hold_ms: 100",
    );
    assert_eq!(e.len(), 1);
    assert!(e[0].contains("wiring.led.max_hold_ms"), "{e:?}");
}

#[test]
fn refuses_a_pull_that_is_not_the_safe_level() {
    let e = with(
        "safe: off",
        "safe: off\n    needs_link: true\n    max_hold_ms: 100\n    external_pull: up",
    );
    assert_eq!(
        e,
        [
            "f.yaml:15: wiring.led.external_pull is `up` but the safe level is low. The resistor must hold the safe level: change the resistor or the safe value."
        ]
    );
    let ok = with(
        "safe: off",
        "safe: off\n    needs_link: true\n    max_hold_ms: 100\n    external_pull: down",
    );
    assert!(ok.is_empty());
}

#[test]
fn a_low_active_output_has_the_other_safe_level() {
    let e = with(
        "safe: off",
        "safe: off\n    active: low\n    needs_link: true\n    max_hold_ms: 5\n    external_pull: down",
    );
    assert!(e[0].contains("the safe level is high"), "{e:?}");
}

#[test]
fn refuses_a_board_the_runtime_has_no_folder_for() {
    let dir = std::env::temp_dir().join(format!("pg-board-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("link/platforms/boards/host")).expect("makes a folder");
    let rules = Rules {
        release: false,
        runtime: Some(dir.clone()),
    };
    let e = run(BASE, &rules);
    assert_eq!(
        e,
        [
            "f.yaml:5: build.board `esp32s3` has no folder in the runtime checkout. Looked for: firmware/boards/esp32s3, link/platforms/boards/esp32s3. Check the spelling of the board."
        ]
    );
    std::fs::create_dir_all(dir.join("link/platforms/boards/esp32s3")).expect("makes a folder");
    assert!(run(BASE, &rules).is_empty());
    std::fs::remove_dir_all(dir).expect("removes it");
}

#[test]
fn refuses_a_development_switch_in_a_release_build() {
    let e = release("dev_open_radio: true\ndev_identity: true\npins: open\n");
    assert_eq!(e.len(), 3, "{e:?}");
    assert_eq!(
        e[0],
        "f.yaml:13: dev_open_radio is `true`, which a release build refuses. Set it back to its safe value, or build without --release."
    );
    assert!(e[2].contains("pins is `open`"));
    assert!(release("").is_empty());
    assert!(run(&format!("{BASE}pins: open\n"), &Rules::default()).is_empty());
}

#[test]
fn refuses_the_memory_transport_in_a_release_build() {
    let text = BASE.replace("[serial]", "[serial, memory]");
    let e = run(
        &text,
        &Rules {
            release: true,
            runtime: None,
        },
    );
    assert_eq!(e.len(), 1);
    assert!(e[0].contains("build.transports is `memory`"));
}

/// The real Blink file says `pin: unknown` until the board is chosen. It may
/// be set while this runs, so the test accepts only the pin error, or none.
#[test]
fn blink_is_refused_only_for_its_pin() {
    let e = real("blink", &Rules::default());
    assert!(e.len() <= 1, "{e:?}");
    assert!(
        e.iter()
            .all(|m| m.starts_with("examples/blink/firmware.yaml:")
                && m.contains("wiring.led.pin is not set.")),
        "{e:?}"
    );
}

#[test]
fn parking_is_refused_for_its_open_pins_and_kinds() {
    let e = real("parking", &Rules::default());
    assert_eq!(
        e.iter().filter(|m| m.contains(".pin is not set.")).count(),
        2,
        "{e:?}"
    );
    assert_eq!(
        e.iter().filter(|m| m.contains(".kind is not set.")).count(),
        2,
        "{e:?}"
    );
    assert_eq!(e.len(), 4);
}
