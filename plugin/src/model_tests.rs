//! Tests of the shape of firmware.yaml: one test for each message of reading.

use crate::model::{Level, Pin, Role};
use crate::read::read;

/// A valid file, the blink wiring with a test pin.
const BASE: &str = "firmware: v1\nname: blink\nproto: p.proto\nbuild:\n  board: esp32s3\n  framework: esp-idf\n  transports: [serial]\nwiring:\n  led:\n    part: output\n    pin: 2\n    safe: off\n";

/// Reads BASE with from replaced by to, and returns the error text.
fn fails(from: &str, to: &str) -> String {
    assert!(BASE.contains(from), "{from} is not in BASE");
    read("f.yaml", &BASE.replacen(from, to, 1))
        .expect_err("reading must fail")
        .to_string()
}

#[test]
fn reads_a_part() {
    let w = read("f.yaml", BASE).expect("reads");
    assert_eq!(
        (w.name.as_str(), w.build.board.value.as_str()),
        ("blink", "esp32s3")
    );
    let p = &w.parts[0];
    assert_eq!(
        (p.role, p.active, p.pin.as_ref().map(|p| p.value.clone())),
        (Role::Output, Level::High, Some(Pin::Number(2)))
    );
    assert_eq!(p.at.line, 9);
}

#[test]
fn reads_settings_and_blocks() {
    let text = format!(
        "{BASE}device_service: true\nsettings:\n  heartbeat_s: 900\nlink:\n  mode: on_demand\npins: open\ndev_identity: true\n"
    );
    let w = read("f.yaml", &text).expect("reads");
    assert_eq!(
        (w.settings[0].name.as_str(), w.settings[0].default.value),
        ("heartbeat_s", 900)
    );
    assert!(
        w.switches.pins_open.value
            && w.switches.dev_identity.value
            && !w.switches.dev_open_radio.value
    );
}

#[test]
fn says_the_nearest_key() {
    assert_eq!(
        fails("    pin: 2", "    pinn: 2"),
        "f.yaml:11:5: unknown key wiring.led.pinn. The nearest known key is `pin`."
    );
}

#[test]
fn lists_the_keys_when_none_is_near() {
    let e = fails("proto: p.proto", "zzzzzzzzzz: p.proto");
    assert!(
        e.starts_with("f.yaml:3:1: unknown key zzzzzzzzzz. The keys here are: firmware, name,"),
        "{e}"
    );
}

#[test]
fn asks_for_a_missing_key() {
    assert_eq!(
        fails("    part: output\n", ""),
        "f.yaml:9: wiring.led.part is not set. Write the part type: led, output, dimmer, button, input, analog or distance."
    );
    assert!(fails("name: blink\n", "").starts_with("f.yaml:1: name is not set."));
}

#[test]
fn refuses_a_bad_value() {
    assert_eq!(
        fails("safe: off", "safe: maybe"),
        "f.yaml:12: wiring.led.safe must be one of on, off, not `maybe`."
    );
    assert!(
        fails("pin: 2", "pin: 99").contains("wiring.led.pin must be a GPIO number from 0 to 63")
    );
    assert!(
        fails("transports: [serial]", "transports: [wifi]")
            .contains("build.transports must be one of serial")
    );
    assert!(
        fails("transports: [serial]", "transports: serial")
            .contains("must be a list such as [serial]")
    );
    assert!(
        fails("name: blink", "name: Blink").contains("name must be a name of lower-case letters")
    );
    assert!(
        fails(
            "  led:\n    part: output\n    pin: 2\n    safe: off\n",
            "  led: 1\n"
        )
        .contains("wiring.led must be a block of keys")
    );
}
