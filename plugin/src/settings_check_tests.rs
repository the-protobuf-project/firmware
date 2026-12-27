//! Tests of what would be lost without a word: a rule that the device does not check, and a name that is a macro.

use crate::settings_tests::{field, read, refused};
use kiln_abi::irv1::Opt;

#[test]
fn a_rule_that_the_device_does_not_check_is_refused_by_its_name() {
    for (type_, rules, want) in [
        (
            "int32",
            &[0xba, 1, 2, 0x0a, 0][..],
            "Settings.a1: the device cannot check (buf.validate.field).cel;",
        ),
        ("int32", &[0xc8, 1, 1], "(buf.validate.field).required;"),
        ("int32", &[0xd8, 1, 3], "(buf.validate.field).ignore;"),
        (
            "int32",
            &[0xea, 1, 1, b'x'],
            "(buf.validate.field).cel_expression;",
        ),
        ("int32", &[0x22, 2, 0x28, 1], "(buf.validate.field).int64;"), // int64.gte on an int32
        ("int64", &[0x1a, 2, 0x28, 1], "(buf.validate.field).int32;"),
        ("bool", &[0x6a, 2, 0x08, 1], "the rule const"),
        ("bool", &[0x1a, 2, 0x28, 1], "(buf.validate.field).int32;"),
        ("int32", &[0x1a, 2, 0x08, 5], "the rule const"),
        (
            "bytes",
            &[0x7a, 5, 0x18, 8, 0x2a, 1, b'x'],
            "the rule prefix",
        ),
        ("enum", &[0x82, 1, 2, 0x18, 1], "the rule in"),
    ] {
        refused(field("a1", 1, type_, rules), "", want);
    }
    let off = field("a1", 1, "bool", &[0xc8, 1, 0, 0xd8, 1, 0]); // required: false, and ignore as it is by default
    assert!(read(vec![off], "  a1: true\n").is_ok());
}

#[test]
fn a_name_that_is_a_macro_is_refused() {
    for bad in [
        "INT32_MIN",
        "EOF",
        "I",
        "kSettings",
        "Settings",
        "stdout",
        "errno",
        "unix",
        "st_mtime",
    ] {
        refused(field(bad, 1, "bool", &[]), "", "the name cannot be used");
    }
    for good in ["int32_min", "eof", "setting", "level2"] {
        let yaml = format!("  {good}: true\n");
        assert!(
            read(vec![field(good, 1, "bool", &[])], &yaml).is_ok(),
            "{good}"
        );
    }
}

#[test]
fn a_rule_over_the_whole_message_is_refused() {
    let mut file = crate::settings_tests::file(vec![field("a1", 1, "bytes", &[0x7a, 2, 0x18, 8])]);
    let yaml = "firmware: v1\nname: x\nproto: x.proto\ndevice_service: true\nbuild:\n  board: b\n  framework: esp-idf\n  transports: [serial]\nwiring:\n  led:\n    part: led\n    pin: 4\n    safe: \"off\"\n";
    let w = crate::read::read("f.yaml", yaml).expect("reads");
    assert!(crate::settings::rows(&w, &file).is_ok());
    file.messages[0].node.options.push(Opt {
        name: "buf.validate.message".into(),
        ..Opt::default()
    });
    let e = crate::settings::rows(&w, &file).expect_err("refused");
    assert!(
        e.contains("buf.validate.message") && e.contains("settings_allowed"),
        "{e}"
    );
}
