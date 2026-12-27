//! Tests of device_service: true: the key, the pin table, and the generated files.

use crate::emit_run::render_all;
use crate::pin_table;
use std::collections::BTreeMap;

/// firmware.yaml with these extra lines at the top level.
fn yaml(extra: &str) -> String {
    format!(
        "firmware: v1\nname: x\nbuild:\n  board: b1\n  framework: esp-idf\n  transports: [serial]\n{extra}wiring:\n  led:\n    part: led\n    kind: gpio\n    pin: 4\n    safe: \"off\"\n"
    )
}

/// A small pin table: pins 0 to 5, 0 is a boot pin, 3 is the flash.
const TABLE: &str = "chip: CHIP-1\nexist:\n  pins: [0, 1, 2, 3, 4, 5]\ninput_only:\n  pins: [0]\nrefused:\n  flash:\n    pins: [3]\n    why: \"flash\"\n";

#[test]
fn proto_may_be_missing_only_with_the_device_service() {
    let read = |y: &str| crate::read::read("t.yaml", y).map_err(|e| e.to_string());
    let e = read(&yaml("")).expect_err("no proto");
    assert!(e.contains("proto"), "{e}");
    let w = read(&yaml("device_service: true\n")).expect("reads");
    assert!(w.device_service && w.proto.is_empty());
    let w = read(&yaml("proto: proto/x.proto\n")).expect("reads");
    assert!(!w.device_service, "off by default");
    assert!(read(&yaml("device_service: yes\n")).is_err());
}

#[test]
fn the_pin_table_gives_two_sets() {
    let t = pin_table::read("pins.yaml", TABLE).expect("reads");
    assert_eq!(
        (t.chip.as_str(), t.exist, t.refused),
        ("chip1", 0x3f, 0b1001)
    );
    let e = pin_table::read("pins.yaml", &TABLE.replace("[3]", "[64]")).expect_err("64");
    assert!(
        e.contains("refused.flash must be a list of pin numbers"),
        "{e}"
    );
    assert_eq!((t.adc, t.pwm), (0, 0), "a table that does not say has none");
    let more = "adc:\n  adc1: [1, 2]\n  adc2: [4]\npwm:\n  pins: [2, 5]\n";
    let t = pin_table::read("pins.yaml", &format!("{TABLE}{more}")).expect("reads");
    assert_eq!((t.adc, t.pwm), (0b1_0110, 0b10_0100));
    let e = pin_table::load(None, "b1").expect_err("no runtime");
    assert!(e.starts_with("parameter runtime: is not set."), "{e}");
}

/// Renders the files of the yaml text in a temporary folder that has the pin table.
fn render(tag: &str, y: &str) -> Vec<(String, String)> {
    let t = std::env::temp_dir().join(format!("fw-device-{tag}-{}", std::process::id()));
    let board = t.join("firmware/boards/b1");
    std::fs::create_dir_all(&board).expect("folder");
    std::fs::write(board.join("pins.yaml"), TABLE).expect("table");
    std::fs::write(t.join("firmware.yaml"), y).expect("yaml");
    std::fs::write(t.join("contract.json"), "{\"max_message\": 244}").expect("contract");
    let p = |n: &str| t.join(n).display().to_string();
    let map: BTreeMap<String, String> = [
        ("wiring", p("firmware.yaml")),
        ("contract", p("contract.json")),
        ("runtime", t.display().to_string()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    let file = kiln_abi::irv1::File::default();
    let out = render_all(&map, Some(&file));
    std::fs::remove_dir_all(&t).expect("cleaned");
    out.expect("renders")
}

#[test]
fn a_project_without_a_proto_gets_the_standard_service_only() {
    let files = render(
        "bare",
        &yaml("device_service: true\npins: open\ndev_open_radio: true\n"),
    );
    let names: Vec<_> = files.iter().map(|f| f.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "gen/firmware/x.wiring.hpp",
            "gen/firmware/x.app.hpp",
            "gen/firmware/x.device.hpp",
            "gen/firmware/x.main.cpp",
            "gen/firmware/x.app_main.cpp"
        ]
    );
    let app = &files[1].1;
    assert!(app.contains("tpp::fw::Probe(\"led\", parts.led)"), "{app}");
    assert!(app.contains(".max_calls = 1, .handlers = x_table::kHandlersNeeded"));
    let device = &files[2].1;
    assert!(
        device.contains("{.exist = 0x3fu, .refused = 0x9u}"),
        "{device}"
    );
    assert!(device.contains(".chip = \"chip1\"") && device.contains(".build = \"b1-esp-idf\""));
    assert!(device.contains(".pins_open = true, .open_radio = true"));
    assert!(device.contains("kReach = tpp::fw::Reach::Cable"));
    for entry in &files[3..] {
        assert!(entry.1.contains("runner, tpp::fw::Reach::Cable)"));
        assert!(entry.1.contains("static x::Store store;"));
    }
}

#[test]
fn a_radio_in_the_transports_makes_radio_the_default() {
    let y = yaml("device_service: true\n").replace("[serial]", "[serial, udp]");
    let files = render("radio", &y);
    assert!(files[2].1.contains("kReach = tpp::fw::Reach::Radio"));
    assert!(
        files[2]
            .1
            .contains(".pins_open = false, .open_radio = false")
    );
}
