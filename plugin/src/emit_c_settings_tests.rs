//! Tests of the settings of a project in C.

use crate::emit_c::{app_h, app_hpp};
use crate::emit_c_settings::Decl;
use crate::emit_model::{Proj, project};
use crate::parts_tests::{HEAD, graph};
use crate::read::read;
use crate::settings::{Kind, Row};

/// A project in C with one method of this name and these settings.
fn proj(method: &str, kinds: &[(&str, Kind)], claim: bool) -> Proj {
    let mut f = graph();
    f.services[0].methods[0].node.name = format!("x.v1.Svc.{method}");
    let yaml =
        format!("{HEAD}  key:\n    part: button\n    pin: 7\n    active: low\nlanguage: c\n");
    let w = read("t.yaml", &yaml).expect("reads");
    let mut p = project(&f, "{\"max_message\": 244}", &w).expect("project");
    let row = |(i, (name, kind)): (usize, &(&str, Kind))| Row {
        name: (*name).into(),
        number: i32::try_from(i).expect("small") + 1,
        kind: *kind,
        secret: false,
        min: 0,
        max: 1,
        default: 0,
    };
    p.settings = Some(Decl {
        rows: kinds.iter().enumerate().map(row).collect(),
        claim,
    });
    p
}

#[test]
fn each_setting_has_a_handle_of_its_type_by_name() {
    let p = proj(
        "Get",
        &[
            ("night", Kind::Flag),
            ("trim", Kind::Signed),
            ("limit", Kind::Unsigned),
            ("label", Kind::Bytes),
        ],
        true,
    );
    let (h, a) = (app_h(&p, "//").expect("header"), app_hpp(&p, "//"));
    for (ty, make, name) in [
        ("flag", "CFlag", "night"),
        ("number", "CNumber", "trim"),
        ("number", "CNumber", "limit"),
        ("bytes", "CBytes", "label"),
    ] {
        assert!(
            h.contains(&format!("  tpp_fw_{ty}_setting {name}; ")),
            "{h}"
        );
        let fill = format!("c_.settings.{name} = tpp::fw::{make}(settings, ::x::setting::{name});");
        assert!(a.contains(&fill), "{a}");
    }
    assert!(h.contains("  x_settings settings; "), "{h}");
    assert!(h.contains("  tpp_fw_number_setting claim_hold; "), "{h}");
    assert!(
        h.contains("  void (*settings_changed)(x_app *app); "),
        "{h}"
    );
    assert!(a.contains("x_app_handlers.settings_changed(&c_);"), "{a}");
}

#[test]
fn a_claim_alone_gives_the_hold_time_and_no_empty_struct() {
    let h = app_h(&proj("Get", &[], true), "//").expect("header");
    assert!(!h.contains("x_settings"), "{h}");
    assert!(
        h.contains(" claim_hold; ") && h.contains("(*settings_changed)"),
        "{h}"
    );
}

#[test]
fn a_method_called_settings_changed_is_refused_only_with_settings() {
    let mut p = proj("SettingsChanged", &[("a", Kind::Flag)], false);
    let e = app_h(&p, "//").expect_err("fails");
    assert!(e.contains("`settings_changed` in C"), "{e}");
    p.settings = None;
    let h = app_h(&p, "//").expect("header");
    assert!(
        !h.contains("claim_hold") && !app_hpp(&p, "//").contains("CNumber"),
        "{h}"
    );
}
