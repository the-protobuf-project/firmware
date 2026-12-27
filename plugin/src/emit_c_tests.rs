//! Tests of the files of a project in C.

use crate::emit::app;
use crate::emit_c::{app_h, app_hpp, snake};
use crate::emit_model::{Proj, project};
use crate::emit_tests::file;
use crate::model::Language;
use crate::read::read;

/// firmware.yaml of a project with one LED; extra goes before the wiring.
fn yaml(extra: &str) -> String {
    format!(
        "firmware: v1\nname: x\nproto: x.proto\n{extra}build:\n  board: esp32s3\n  framework: esp-idf\n  transports: [serial]\nwiring:\n  led:\n    part: led\n    kind: gpio\n    pin: 4\n    safe: \"off\"\n"
    )
}

/// The project of the hand-made graph, in C, with its one method renamed.
fn proj(method: &str) -> Proj {
    let mut f = file();
    f.services[0].methods[0].node.name = format!("x.v1.Svc.{method}");
    let w = read("t.yaml", &yaml("language: c\n")).expect("reads");
    project(&f, "{\"max_message\": 244}", &w).expect("project")
}

#[test]
fn the_language_is_cpp_unless_the_file_says_c() {
    let lang = |extra: &str| read("t.yaml", &yaml(extra)).map(|w| w.language);
    assert_eq!(lang(""), Ok(Language::Cpp));
    assert_eq!(lang("language: cpp\n"), Ok(Language::Cpp));
    assert_eq!(lang("language: c\n"), Ok(Language::C));
    assert_eq!(
        lang("language: rust\n").expect_err("fails").to_string(),
        "t.yaml:4: language must be one of c, cpp, not `rust`."
    );
}

#[test]
fn a_method_name_becomes_a_c_name() {
    for (from, to) in [
        ("SwitchLed", "switch_led"),
        ("GetLEDState", "get_led_state"),
        ("GetV2", "get_v2"),
        ("Get", "get"),
        ("Switch", "switch_"),
        ("Set_Mode", "set_mode"),
    ] {
        assert_eq!(snake(from), to);
    }
}

#[test]
fn the_header_has_the_parts_and_the_handlers() {
    let h = app_h(&proj("Get"), "//").expect("header");
    assert!(h.contains("  tpp_fw_led led; /**< The part \"led\". */"));
    assert!(h.contains("int32_t (*get)(x_app *app, const x_v1_Req *request, x_v1_Res *reply);"));
    assert!(h.contains("extern const x_handlers x_app_handlers;"));
}

#[test]
fn only_a_project_in_c_asks_which_methods_there_are() {
    let mut p = proj("Get");
    assert!(app(&p, "//").contains("if (st && app->has_Get()) st = service.Get()"));
    assert!(app_hpp(&p, "//").contains("static bool has_Get()"));
    p.language = Language::Cpp;
    assert!(app(&p, "//").contains("      if (st) st = service.Get()"));
}

#[test]
fn a_project_without_parts_has_no_empty_struct() {
    let mut p = proj("Get");
    p.parts.clear();
    let h = app_h(&p, "//").expect("header");
    assert!(!h.contains("x_parts"), "{h}");
}

#[test]
fn a_name_that_is_taken_and_a_part_without_c_are_refused() {
    let e = app_h(&proj("LinkUp"), "//").expect_err("fails");
    assert!(e.contains("the method LinkUp is `link_up` in C"), "{e}");
    let mut p = proj("Get");
    p.parts[0].ty = "tpp::fw::Button";
    let e = app_h(&p, "//").expect_err("fails");
    assert!(
        e.contains("wiring.led: this part has no C interface yet"),
        "{e}"
    );
}
