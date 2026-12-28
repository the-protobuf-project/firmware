//! Tests of `transports: [bluetooth]`: where it is allowed, the name, and the entry.

use crate::bluetooth::{Name, name};
use crate::emit_entry::{app_main_cpp, main_cpp};
use crate::emit_model::Proj;
use crate::error::Error;
use crate::model::Wiring;

/// A wiring over Bluetooth for ESP-IDF.
const BASE: &str = "firmware: v1\nname: blink\nproto: p.proto\nbuild:\n  board: esp32s3\n  framework: esp-idf\n  transports: [bluetooth]\nwiring:\n  led:\n    part: output\n    pin: 2\n    safe: off\n";

/// Reads BASE with from replaced by to and more at the end.
fn read(from: &str, to: &str, more: &str) -> Result<Wiring, String> {
    assert!(BASE.contains(from), "{from}");
    let y = format!("{}{more}", BASE.replacen(from, to, 1));
    crate::read::read("f.yaml", &y).map_err(|e: Error| e.to_string())
}

/// The entry for this name.
fn entry(n: Name) -> String {
    let p = Proj {
        name: "blink".into(),
        ns: "blink::v1".into(),
        bluetooth: Some(n),
        ..Proj::default()
    };
    app_main_cpp(&p, "//")
}

#[test]
fn bluetooth_stands_alone_and_needs_esp_idf_and_the_board_with_the_port() {
    assert!(read("", "", "").is_ok());
    for (from, to) in [
        ("esp-idf", "arduino"),
        ("esp-idf", "host"),
        ("esp32s3", "pico2w"),
        ("[bluetooth]", "[serial, bluetooth]"),
        ("[bluetooth]", "[bluetooth, bluetooth]"),
        ("[bluetooth]", "[bluetooth, usb]"),
    ] {
        let e = read(from, to, "").expect_err(to);
        assert!(
            e.starts_with("f.yaml:7: build.transports must be used alone, on the board esp32s3 with the framework esp-idf, when it is "),
            "{to}: {e}"
        );
    }
}

#[test]
fn phones_see_find_name_or_the_project_name() {
    let of = |more: &str| name(&read("", "", more).expect("reads"));
    assert_eq!(of(""), Some(Name::Project));
    assert_eq!(of("find:\n  name: Desk\n"), Some(Name::Find));
    let serial = read("[bluetooth]", "[serial]", "").expect("reads");
    assert_eq!(name(&serial), None);
    assert!(entry(Name::Project).contains("Connect(store, memory, \"blink\", "));
    let t = entry(Name::Find);
    assert!(
        t.contains("Connect(store, memory, TPP_FW_FIND_NAME, "),
        "{t}"
    );
    assert!(t.contains("#include \"blink.find.h\"\n"), "{t}");
    assert!(!entry(Name::Project).contains("find.h"));
}

#[test]
fn a_name_that_does_not_fit_and_fast_pair_are_refused() {
    let long = format!("name: {}", "x".repeat(30));
    let e = read("name: blink", &long, "").expect_err("30 bytes");
    assert!(e.starts_with("f.yaml:2: name must be at most 29"), "{e}");
    assert!(read("name: blink", &long, "find:\n  name: Desk\n").is_ok());
    let fits = format!("name: {}", "x".repeat(29));
    assert!(read("name: blink", &fits, "").is_ok());
    let e = read("", "", "find:\n  name: A\n  fast_pair: x.local\n").expect_err("fast pair");
    assert!(e.contains("find.fast_pair must be left out"), "{e}");
}

#[test]
fn the_entry_makes_the_outputs_safe_then_ends_the_adc_source_then_starts_the_radio() {
    let t = entry(Name::Project);
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s} is not in {t}"));
    let order = [
        "static tpp::link::bluetooth::Memory<> memory;",
        "static blink::v1::Store store;",
        "app.wire(runner)",
        "runner.boot(",
        "if (!wired)",
        "tpp_hw_radio_starts();",
        "tpp::link::bluetooth::Connect(",
        "app.bind(",
        "runner.start(",
    ];
    assert!(order.windows(2).all(|w| at(w[0]) < at(w[1])), "{t}");
    assert!(t.contains("#if !CONFIG_BT_NIMBLE_ENABLED\n#error"), "{t}");
    for no in ["serial", "uart0", "UART0", "\"usb\"", "@"] {
        assert!(!t.contains(no), "{no} in {t}");
    }
}

#[test]
fn the_program_for_a_computer_stays_on_a_serial_line() {
    let p = Proj {
        bluetooth: Some(Name::Project),
        ..Proj::default()
    };
    assert_eq!(main_cpp(&p, "//"), main_cpp(&Proj::default(), "//"));
}

#[test]
fn the_device_service_hears_that_the_peer_comes_over_a_radio() {
    let radio = crate::emit_device::entry(&entry(Name::Project));
    assert!(!radio.contains("Reach::Cable"), "{radio}");
    let cable = crate::emit_device::entry(&app_main_cpp(&Proj::default(), "//"));
    assert!(cable.contains("Reach::Cable"), "{cable}");
}
