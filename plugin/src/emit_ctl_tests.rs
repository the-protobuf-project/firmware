//! Tests of the command-line client: the words of the commands and the help texts.
//! The whole file is compared in testdata, and compiled and run in examples/.

use crate::emit_ctl::{command, sentence};

#[test]
fn a_method_becomes_a_word_with_dashes() {
    for (method, want) in [
        ("SwitchLed", "switch-led"),
        ("GetLEDState", "get-led-state"),
        ("Echo", "echo"),
        ("Set2Things", "set2-things"),
        ("Read_All", "read-all"),
    ] {
        assert_eq!(command(method), want);
    }
}

#[test]
fn the_help_is_the_first_sentence_safe_inside_a_c_string() {
    assert_eq!(sentence(" Reads the LED.\n It is on.\n"), "Reads the LED.");
    assert_eq!(sentence("No stop"), "No stop");
    assert_eq!(
        sentence("Version 1.2 of \"x\"."),
        "Version 1.2 of \\\"x\\\"."
    );
    assert_eq!(sentence("a\\b ??= c"), "a\\\\b ?\\?= c");
    assert_eq!(sentence(""), "");
}
