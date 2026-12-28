//! Tests of the end of what a program said.

use crate::said::{end, reason};

#[test]
fn lines_of_progress_become_the_last_one() {
    let four = "Compressed 9 bytes\nWriting at 0x00010000... (3 %)\rWriting at 0x00014000... (50 %)\rWriting at 0x00018000... (97 %)\nlost it\n";
    assert_eq!(
        end(four),
        "Compressed 9 bytes\nWriting at 0x00018000... (97 %)\nlost it"
    );
    let five = "Reading [=> ] 1.0% 1/9 [0:01]\nReading [==>] 99.5% 8/9 [0:09]\n\nA fatal error\n";
    assert_eq!(end(five), "Reading [==>] 99.5% 8/9 [0:09]\nA fatal error");
    assert_eq!(end("a %d\nb %s\n"), "a %d\nb %s", "no number, no progress");
    assert_eq!(end(""), "");
}

#[test]
fn a_long_text_keeps_its_end_and_says_so() {
    let long: Vec<String> = (1..=50).map(|i| format!("line {i}")).collect();
    let e = end(&long.join("\n"));
    assert!(
        e.starts_with("(30 lines before this are left out)\nline 31\n"),
        "{e}"
    );
    assert!(e.ends_with("line 50"), "{e}");
}

#[test]
fn the_reason_is_the_last_line_that_says_error() {
    let real = "esptool v5.7.0\nERROR: A fatal error occurred: Could not open P\n\nHint: Check if the port is correct";
    assert_eq!(
        reason(real),
        "ERROR: A fatal error occurred: Could not open P"
    );
    assert_eq!(reason("one\ntwo\n----\n"), "two");
    assert_eq!(reason(""), "");
}
