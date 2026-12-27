//! Tests of settings without the standard service, and of the application's word.

use crate::emit_settings::settings_hpp;
use crate::settings::{Kind, Row};
use crate::settings_service::{message, note};
use kiln_abi::irv1::{File, Message, Node};

/// A firmware.yaml with these lines before build: and at its end.
fn yaml(top: &str, end: &str) -> String {
    format!(
        "firmware: v1\nname: x\nproto: x.proto\n{top}build:\n  board: b\n  framework: esp-idf\n  transports: [serial]\nwiring:\n  led:\n    part: led\n    pin: 4\n    safe: \"off\"\n{end}"
    )
}

#[test]
fn a_settings_block_without_the_service_is_refused_at_its_line() {
    let block = "settings:\n  every: 5\n";
    for (top, line) in [("", 13), ("device_service: false\n", 14)] {
        let e = crate::read::read("f.yaml", &yaml(top, block))
            .expect_err("refused")
            .to_string();
        assert!(e.starts_with(&format!("f.yaml:{line}: ")), "{e}");
        assert!(
            e.contains("device_service") && e.contains("settings:"),
            "{e}"
        );
    }
    assert!(crate::read::read("f.yaml", &yaml("device_service: true\n", block)).is_ok());
    assert!(crate::read::read("f.yaml", &yaml("", "")).is_ok());
}

#[test]
fn a_message_settings_without_the_service_is_said_in_the_base() {
    let file = |name: &str| File {
        messages: vec![Message {
            node: Node {
                name: name.into(),
                ..Node::default()
            },
            ..Message::default()
        }],
        ..File::default()
    };
    assert!(message(&file("x.v1.Settings")).is_some());
    assert!(message(&file("x.v1.LampSettings")).is_none());
    let base = "/// The base of the owner's App.\ntemplate <class App>\n";
    let text = note(base.into(), "x.proto").expect("a base");
    assert!(
        text.contains("Settings of x.proto is an ordinary message"),
        "{text}"
    );
    assert!(note("no base".into(), "x.proto").is_err());
}

#[test]
fn the_application_is_asked_about_every_setting_by_name() {
    let row = |name: &str, kind| Row {
        name: name.into(),
        number: 1,
        kind,
        secret: false,
        min: 0,
        max: 1,
        default: 0,
    };
    let rows = [
        row("on", Kind::Flag),
        row("big", Kind::Unsigned),
        row("level", Kind::Signed),
        row("label", Kind::Bytes),
    ];
    let text = settings_hpp("x", &rows, "// head");
    for want in [
        "  bool on{};",
        "  std::int64_t big{};",
        "  std::int32_t level{};",
        "  tpp::fw::SettingValue label{};",
        "  all.on = next.number(setting::on) != 0;",
        "  all.label = next.value(setting::label);",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }
}
