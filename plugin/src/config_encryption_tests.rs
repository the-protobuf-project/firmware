//! Tests of config/encryption.ini: its values, a project that is older than it, and that the generated text is the same for both.

use crate::config::{Config, read};
use crate::encryption::{add_switch, is_on, marker_switch};
use crate::read::read_with;
use std::collections::BTreeMap;

/// The other files, and this encryption.ini when there is one.
fn config(encryption: Option<&str>) -> Result<Config, String> {
    let mut files: BTreeMap<String, String> = [
        ("usb.ini", "[usb]\nport = usb\n"),
        ("bluetooth.ini", "[bluetooth]\nenabled = no\nstart_with = usb\n"),
        ("device.ini", "[device]\nname = x\nversion = 1\nconsole = none\nmain_stack = 8192\noptimize = size\nflash = 8MB\n"),
    ]
    .map(|(n, t)| (n.to_owned(), t.to_owned()))
    .into();
    if let Some(t) = encryption {
        files.insert("encryption.ini".into(), t.into());
    }
    read("config/", &files).map_err(|e| e.to_string())
}

/// firmware.yaml with these lines at the end.
fn yaml(more: &str) -> String {
    format!(
        "firmware: v1\nname: lamp\nproto: l.proto\nbuild:\n  board: esp32s3\n  framework: esp-idf\nwiring:\n  led:\n    part: led\n    pin: 4\n    safe: \"off\"\n{more}"
    )
}

#[test]
fn both_values_and_every_number_reach_the_build() {
    for (on, id) in [("no", "0"), ("yes", "7"), ("yes", "255")] {
        let c = config(Some(&format!(
            "[encryption]\nenabled = {on}\nkey_id = {id}\n"
        )));
        let c = c.expect("good");
        let d = c.defines();
        assert!(d.contains(&format!("-DTPP_CFG_ENCRYPTION_ENABLED={on}")));
        assert!(d.contains(&format!("-DTPP_CFG_ENCRYPTION_KEY_ID={id}")));
        let w = read_with("f.yaml", &yaml(""), Some(c)).expect("reads");
        assert_eq!(is_on(&w), on == "yes");
    }
}

#[test]
fn an_older_project_without_the_file_is_not_encrypted() {
    let c = config(None).expect("good");
    assert_eq!(c.get("encryption", "enabled"), "no");
    assert!(!is_on(
        &read_with("f.yaml", &yaml(""), Some(c)).expect("reads")
    ));
}

#[test]
fn a_mistake_is_an_error_and_never_a_plain_link() {
    for (text, says) in [
        (
            "[encryption]\nenabled = on\nkey_id = 1\n",
            "ini:2: [encryption] enabled must be one of no, yes, not `on`.",
        ),
        (
            "[encryption]\nenabled = yes\nkey_id = 256\n",
            "ini:3: [encryption] key_id must be a whole number from 0 to 255",
        ),
        ("[encryption]\nenabled = yes\nkey_id = 01\n", "ini:3:"),
        (
            "[encryption]\nenabeld = yes\nkey_id = 1\n",
            "The nearest known key is `enabled`.",
        ),
        (
            "[encryption]\nenabled = yes\n",
            "[encryption] key_id is not set.",
        ),
        ("", "the section [encryption] is missing."),
    ] {
        let e = config(Some(text)).expect_err(text);
        assert!(
            e.starts_with("config/encryption.ini:") && e.contains(says),
            "{e}"
        );
    }
}

#[test]
fn firmware_yaml_points_to_the_ini_whatever_its_block_says() {
    for block in ["encryption:\n  key_id: 1\n", "encryption:\n  x: 1\n"] {
        let e = read_with("f.yaml", &yaml(block), config(None).ok()).expect_err("refused");
        let e = e.to_string();
        assert!(
            e.contains("encryption must be left out: config/encryption.ini says"),
            "{e}"
        );
    }
}

#[test]
fn the_generated_text_leaves_the_choice_to_the_build() {
    let p = crate::emit_model::Proj::default();
    let t = add_switch(crate::emit::app(&p, "//")).expect("the shape of the base");
    for want in [
        ", .secure = TPP_LINK_SECURITY != 0}",
        "{.id = TPP_FW_LINK_KEY_ID, .bytes = tpp_fw_link_key}",
        ", .security = LinkSecurity()}",
    ] {
        assert_eq!(t.matches(want).count(), 1, "{want} in {t}");
    }
    assert!(add_switch("another shape".into()).is_err());
    assert!(marker_switch("#").contains("if(TPP_CFG_ENCRYPTION_ENABLED STREQUAL \"yes\")"));
}
