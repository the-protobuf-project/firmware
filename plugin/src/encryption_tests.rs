//! Tests of the block encryption: of firmware.yaml, and of what it changes.

use crate::encryption::{add, entry};
use crate::read::read;

/// A project with this framework and these lines at the end.
fn yaml(framework: &str, more: &str) -> String {
    format!(
        "firmware: v1\nname: x\nproto: x.proto\nbuild:\n  board: esp32s3\n  framework: {framework}\n  transports: [serial]\nwiring:\n  led:\n    part: led\n    pin: 4\n    safe: \"off\"\n{more}"
    )
}

/// The error of these lines.
fn fails(framework: &str, more: &str) -> String {
    read("f.yaml", &yaml(framework, more))
        .expect_err(more)
        .to_string()
}

#[test]
fn it_is_off_without_the_block_and_takes_every_number_of_a_key() {
    let of = |more: &str| {
        read("f.yaml", &yaml("esp-idf", more))
            .expect("reads")
            .encryption
    };
    assert_eq!(of(""), None);
    for n in [0u8, 1, 255] {
        let got = of(&format!("encryption:\n  key_id: {n}\n")).expect("on");
        assert_eq!((got.value, got.at.line), (n, 14));
    }
    let host = read("f.yaml", &yaml("host", "encryption:\n  key_id: 1\n"));
    assert!(host.expect("reads").encryption.is_some());
}

#[test]
fn a_wrong_block_is_an_error_and_never_a_plain_link() {
    for bad in ["256", "-1", "1.5", "\"1\"", "abc"] {
        let e = fails("esp-idf", &format!("encryption:\n  key_id: {bad}\n"));
        assert!(
            e.starts_with(
                "f.yaml:14: encryption.key_id must be a whole number from 0 to 255, not "
            ),
            "{e}"
        );
    }
    let e = fails("esp-idf", "encryption: true\n");
    assert!(e.contains("encryption must be a block of keys"), "{e}");
    let e = fails("esp-idf", "encryption:\n  key: 00ff\n");
    assert!(e.contains("encryption.key"), "{e}");
    let e = fails("arduino", "encryption:\n  key_id: 1\n");
    assert!(e.contains("build.framework must be esp-idf or host"), "{e}");
}

#[test]
fn a_base_of_another_shape_is_an_error_and_not_a_plain_link() {
    assert!(add("nothing to change here".into(), 1).is_err());
}

#[test]
fn the_entry_for_bluetooth_no_longer_says_that_anyone_can_use_the_device() {
    let p = crate::emit_model::Proj {
        bluetooth: Some(crate::bluetooth::Name::Project),
        ..crate::emit_model::Proj::default()
    };
    let plain = crate::emit_entry::app_main_cpp(&p, "//");
    assert!(plain.contains("not encrypted"), "{plain}");
    let secure = entry(&plain);
    assert!(!secure.contains("not encrypted"), "{secure}");
    assert!(secure.contains("opens no session"), "{secure}");
}
