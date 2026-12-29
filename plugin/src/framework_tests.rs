//! Tests of the frameworks and of `libraries:`.

use crate::read::read;

/// Blink's wiring for Arduino.
const BASE: &str = "firmware: v1\nname: blink\nproto: p.proto\nbuild:\n  board: esp32s3\n  framework: arduino\n  transports: [serial]\nwiring:\n  led:\n    part: output\n    pin: 2\n    safe: off\n";

/// Reads BASE with from replaced by to and more at the end; the error text, or the libraries.
fn with(from: &str, to: &str, more: &str) -> Result<Vec<String>, String> {
    assert!(BASE.contains(from), "{from} is not in BASE");
    read("f.yaml", &format!("{}{more}", BASE.replacen(from, to, 1)))
        .map(|w| w.libraries.into_iter().map(|l| l.value).collect())
        .map_err(|e| e.to_string())
}

/// The error of a line `libraries:` with this value.
fn refused(list: &str) -> String {
    with("", "", &format!("libraries: {list}\n")).expect_err("must be refused")
}

#[test]
fn an_unknown_framework_is_refused_with_the_known_ones() {
    let e = with("arduino", "ardiuno", "").expect_err("unknown");
    assert_eq!(
        e,
        "f.yaml:6: build.framework must be a framework that the generator knows: esp-idf, arduino or host (a build for the computer), not `ardiuno`."
    );
    for known in ["esp-idf", "host"] {
        assert_eq!(with("arduino", known, ""), Ok(vec![]), "{known}");
    }
}

#[test]
fn arduino_is_for_the_board_that_has_it() {
    let e = with("esp32s3", "pico2w", "").expect_err("no Arduino build");
    assert!(
        e.starts_with("f.yaml:5: build.board must be esp32s3"),
        "{e}"
    );
}

#[test]
fn libraries_are_read_in_order() {
    let l = with(
        "",
        "",
        "libraries: [Preferences, WiFi, Adafruit_NeoPixel]\n",
    );
    assert_eq!(
        l.expect("reads"),
        ["Preferences", "WiFi", "Adafruit_NeoPixel"]
    );
    assert_eq!(with("", "", "libraries: []\n"), Ok(vec![]));
}

#[test]
fn libraries_without_arduino_say_why_they_are_refused() {
    for f in ["esp-idf", "host"] {
        let e = with("arduino", f, "libraries: [WiFi]\n").expect_err("Arduino only");
        assert!(
            e.starts_with("f.yaml:13: libraries is a list of Arduino libraries")
                && e.contains(&format!("`{f}`"))
                && e.contains("framework: arduino"),
            "{e}"
        );
    }
}

#[test]
fn a_library_name_is_a_name_and_not_a_path() {
    for bad in ["../x", "a/b", "/abs", ".", "\"a b\"", "2x", "a__b", "\"\""] {
        let e = refused(&format!("[{bad}]"));
        assert!(e.contains("f.yaml:13: libraries must be"), "{bad}: {e}");
    }
    assert!(refused("WiFi").contains("a list of Arduino library names"));
}

#[test]
fn a_library_twice_or_one_of_ours_is_refused() {
    assert!(refused("[WiFi, SD, WiFi]").contains("names each library once"));
    assert!(refused("[WiFi, wifi]").contains("names each library once"));
    for ours in ["nanopb", "tpp_link", "TPP_firmware", "blink_messages"] {
        let e = refused(&format!("[{ours}]"));
        assert!(e.contains("fw adds nanopb"), "{ours}: {e}");
    }
}

#[test]
fn names_that_arduino_h_uses_are_refused_for_arduino_only() {
    for (from, to, key) in [
        ("  led:", "  LED_BUILTIN:", "wiring.LED_BUILTIN"),
        ("  led:", "  Serial:", "wiring.Serial"),
        ("name: blink", "name: setup", "name"),
    ] {
        let e = with(from, to, "").expect_err("taken by Arduino.h");
        assert!(e.contains(key) && e.contains("Arduino uses"), "{e}");
        let idf = BASE.replacen("arduino", "esp-idf", 1).replacen(from, to, 1);
        assert!(read("f.yaml", &idf).is_ok(), "{to} is fine for ESP-IDF");
    }
}

#[test]
fn usb_stands_alone_and_needs_the_chip() {
    let usb = |framework: &str, list: &str| {
        let y = BASE
            .replace("framework: arduino", &format!("framework: {framework}"))
            .replace("[serial]", list);
        read("f.yaml", &y)
            .map(|w| crate::framework::usb(&w.build))
            .map_err(|e| e.to_string())
    };
    assert_eq!(usb("esp-idf", "[usb]"), Ok(true));
    assert_eq!(usb("arduino", "[usb]"), Ok(true));
    assert_eq!(usb("esp-idf", "[serial]"), Ok(false));
    for (f, l) in [
        ("arduino", "[serial, usb]"),
        ("host", "[usb]"),
        ("esp-idf", "[serial, usb]"),
    ] {
        let e = usb(f, l).expect_err("refused");
        assert!(
            e.starts_with("f.yaml:7: build.transports must be used alone"),
            "{e}"
        );
    }
}
