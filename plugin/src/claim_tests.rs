//! Tests of the line claim: of firmware.yaml.

use crate::claim::add;
use crate::read::read;

/// A project with a button and an LED, and the claim line that the test gives.
fn yaml(claim: &str) -> String {
    format!(
        "firmware: v1\nname: x\nproto: x.proto\nbuild:\n  board: esp32s3\n  framework: esp-idf\n  transports: [serial]\nwiring:\n  led:\n    part: led\n    pin: 4\n    safe: \"off\"\n  key:\n    part: button\n    pin: 5\n    active: low\n{claim}"
    )
}

#[test]
fn the_claim_is_off_without_the_line() {
    assert_eq!(read("f.yaml", &yaml("")).expect("reads").claim, None);
    let off = read("f.yaml", &yaml("claim: false\n")).expect("reads");
    assert_eq!(off.claim, None);
}

#[test]
fn the_line_names_the_button() {
    let w = read("f.yaml", &yaml("claim: key\n")).expect("reads");
    assert_eq!(w.claim.expect("on").value, "key");
}

#[test]
fn another_value_is_refused_with_what_to_write() {
    for bad in ["true", "led", "nothing"] {
        let e = read("f.yaml", &yaml(&format!("claim: {bad}\n")))
            .expect_err("refused")
            .to_string();
        assert_eq!(
            e,
            format!(
                "f.yaml:17: claim must be the name of a wired button (holding it gives the claim up), or false, not `{bad}`."
            )
        );
    }
}

#[test]
fn a_base_of_another_shape_is_an_error_and_not_a_base_without_the_claim() {
    let e = add("no base".into(), &crate::emit_model::Proj::default(), "key").expect_err("refused");
    assert!(e.contains("exactly once"), "{e}");
}
