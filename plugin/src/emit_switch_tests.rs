//! Tests of the entry of a project with config/: the order of a start, and what is behind which definition.

use crate::emit_model::Proj;
use crate::emit_switch::app_main_cpp;

/// What the C preprocessor leaves of the text for these two definitions (the file uses only #if, #elif, #else and #endif of them).
fn seen(text: &str, wire: bool, radio: bool) -> String {
    let holds = |c: &str| {
        c.split(" && ").all(|t| match t {
            "TPP_FW_HAS_WIRE" => wire,
            "!TPP_FW_HAS_WIRE" => !wire,
            "TPP_FW_HAS_BLUETOOTH" => radio,
            "!TPP_FW_HAS_BLUETOOTH" => !radio,
            other => panic!("unknown condition {other}"),
        })
    };
    let (mut out, mut on, mut done) = (String::new(), true, true);
    for line in text.lines() {
        if let Some(c) = line.strip_prefix("#if ") {
            on = holds(c);
            done = on;
        } else if let Some(c) = line.strip_prefix("#elif ") {
            on = !done && holds(c);
            done |= on;
        } else if line == "#else" {
            on = !done;
        } else if line == "#endif" {
            on = true;
        } else if on {
            out.push_str(line.split("//").next().unwrap_or(line));
            out.push('\n');
        }
    }
    out
}

#[test]
fn every_choice_has_only_its_own_code_and_boots_first() {
    let t = app_main_cpp(&Proj::default(), "//");
    let wire = seen(&t, true, false);
    assert!(
        wire.contains("auto conn = wire();") && !wire.contains("luetooth"),
        "{wire}"
    );
    let radio = seen(&t, false, true);
    assert!(
        radio.contains("auto conn = radio();") && !radio.contains("serial"),
        "{radio}"
    );
    let both = seen(&t, true, true);
    assert!(both.contains("choice.open(runner.life() == tpp::fw::Life::Safe, wire, radio)"));
    assert!(seen(&t, false, false).contains("#error"));
    for text in [wire, radio, both] {
        let at = |w: &str| text.find(w).unwrap_or_else(|| panic!("{w} in {text}"));
        assert!(at("app.wire(runner)") < at("runner.boot("));
        assert!(at("runner.boot(") < at("if (!wired)") && at("if (!wired)") < at("auto conn"));
        assert!(at("auto conn") < at("app.bind(") && at("app.bind(") < at("runner.start("));
        assert_eq!(text.matches("auto conn").count(), 1);
    }
}

#[test]
fn a_radio_that_fails_gives_the_random_numbers_back_and_the_device_service_hears_what_is_open() {
    let p = Proj {
        device: true,
        ..Proj::default()
    };
    let t = app_main_cpp(&p, "//");
    let failed = t.find("tpp_hw_radio_failed();").expect("failed");
    assert!(t.find("if (!made) {").expect("test") < failed);
    assert!(t.contains("tpp::fw::OnBluetooth() ? tpp::fw::Reach::Radio : tpp::fw::Reach::Cable"));
    assert!(!app_main_cpp(&Proj::default(), "//").contains("Reach"));
}
