//! Tests of the parts of a project in C: buttons, analog sensors and dimmers.

use crate::check::{Rules, check};
use crate::emit::app;
use crate::emit_c::{app_h, app_hpp};
use crate::emit_model::{Proj, project};
use crate::parts_tests::{HEAD, graph};
use crate::read::read;

/// One part of each kind.
const ALL: &str = "  led:\n    part: led\n    pin: 2\n    safe: \"off\"\n  rgb:\n    part: led\n    kind: ws2812\n    pin: 3\n    safe: \"off\"\n  front-key:\n    part: button\n    pin: 7\n    active: low\n  pot:\n    part: analog\n    pin: 1\n  fan:\n    part: dimmer\n    pin: 4\n    safe: \"off\"\n";

/// firmware.yaml of a project in C with these parts.
fn yaml(parts: &str) -> String {
    format!("{HEAD}{parts}language: c\n")
}

/// The project in C with these parts and one method of this name.
fn proj(parts: &str, method: &str) -> Proj {
    let mut f = graph();
    f.services[0].methods[0].node.name = format!("x.v1.Svc.{method}");
    let w = read("t.yaml", &yaml(parts)).expect("reads");
    project(&f, "{\"max_message\": 244}", &w).expect("project")
}

#[test]
fn every_kind_of_part_has_its_handle_in_the_c_header() {
    let h = app_h(&proj(ALL, "Get"), "//").expect("header");
    for line in [
        "  tpp_fw_led led; /**< The part \"led\". */",
        "  tpp_fw_led rgb; /**< The part \"rgb\". */",
        "  tpp_fw_button front_key; /**< The part \"front_key\". */",
        "  tpp_fw_analog pot; /**< The part \"pot\". */",
        "  tpp_fw_dimmer fan; /**< The part \"fan\". */",
    ] {
        assert!(h.contains(line), "{line}\n{h}");
    }
}

#[test]
fn only_a_button_adds_its_two_events_to_the_table() {
    let p = proj(ALL, "Get");
    let h = app_h(&p, "//").expect("header");
    assert_eq!(h.matches("_pressed)(x_app *app);").count(), 1, "{h}");
    assert_eq!(h.matches("_released)(x_app *app);").count(), 1, "{h}");
    assert!(
        h.contains("  void (*front_key_pressed)(x_app *app);"),
        "{h}"
    );
    let a = app_hpp(&p, "//");
    assert!(
        a.contains("if (x_app_handlers.front_key_released != nullptr) x_app_handlers.front_key_released(&c_);"),
        "{a}"
    );
    assert!(
        a.contains("c_.parts.pot = tpp::fw::CHandle(parts.pot);"),
        "{a}"
    );
    // The base calls the same names on the App.
    assert!(app(&p, "//").contains("app->front_key_pressed()"));
}

#[test]
fn a_method_with_the_name_of_an_event_is_refused_at_the_line_of_the_part() {
    let one = "  key:\n    part: button\n    pin: 7\n    active: low\n";
    let e = app_h(&proj(one, "KeyPressed"), "//").expect_err("fails");
    assert!(e.starts_with("t.yaml:9: wiring.key: "), "{e}");
    assert!(e.contains("`key_pressed`"), "{e}");
    assert!(app_h(&proj(one, "KeyHeld"), "//").is_ok());
}

#[test]
fn a_part_that_c_does_not_know_is_refused_at_its_line() {
    let mut p = proj("  pot:\n    part: analog\n    pin: 1\n", "Get");
    p.parts[0].ty = "tpp::fw::Later";
    let e = app_h(&p, "//").expect_err("fails");
    assert!(
        e.starts_with("t.yaml:9: wiring.pot: this part has no C interface yet"),
        "{e}"
    );
}

#[test]
fn the_wiring_is_refused_in_c_as_it_is_in_cpp() {
    let button = |i: usize| format!("  b{i}:\n    part: button\n    pin: {}\n", 10 + i);
    let five: String = (0..5).map(button).collect();
    for bad in [
        "  fan:\n    part: dimmer\n    pin: 4\n",
        "  fan:\n    part: dimmer\n    pin: 4\n    safe: \"off\"\n    pwm_hz: 40001\n",
        "  a:\n    part: button\n    pin: 7\n  b:\n    part: analog\n    pin: 7\n",
        five.as_str(),
    ] {
        let errors = |text: &str| -> Vec<String> {
            let w = read("t.yaml", text).expect("reads");
            let found = check(&w, &Rules::default());
            found.iter().map(ToString::to_string).collect()
        };
        let c = errors(&yaml(bad));
        assert_eq!(c, errors(&format!("{HEAD}{bad}")), "{bad}");
        assert!(!c.is_empty() && c[0].starts_with("t.yaml:"), "{c:?}");
    }
}
