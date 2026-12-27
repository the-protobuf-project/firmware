//! Tests of the one rule of names: where they are read, and what the generated files do with them.

use crate::names::{Kind, problem};
use crate::parts_tests::HEAD;
use crate::read::read;

/// Reads a wiring with one led of the given name; the error text, or None.
fn part(name: &str) -> Option<String> {
    let y = format!("{HEAD}  {name}:\n    part: led\n    pin: 4\n    safe: \"off\"\n");
    read("t.yaml", &y).err().map(|e| e.to_string())
}

#[test]
fn a_part_name_is_a_letter_then_letters_digits_dash_and_underscore() {
    for ok in ["led", "Led2", "status-led", "a_b", "x1"] {
        assert_eq!(part(ok), None, "{ok}");
    }
    for bad in [
        "2led",
        "_led",
        "-led",
        "a.b",
        "a b",
        "ä",
        "a__b",
        &"a".repeat(33),
    ] {
        let e = part(&format!("\"{bad}\"")).unwrap_or_else(|| panic!("{bad} was accepted"));
        assert!(e.starts_with("t.yaml:") && e.contains("wiring."), "{e}");
    }
}

#[test]
fn quotes_backslashes_and_newlines_cannot_make_a_part_name() {
    for bad in ["a\\\"b", "a\\\\b", "a\\nb", "a\\\"}, {.part = \\\"x"] {
        let e = part(&format!("\"{bad}\"")).unwrap_or_else(|| panic!("{bad} was accepted"));
        assert!(e.contains("letters, digits"), "{e}");
    }
}

#[test]
fn keywords_and_names_of_the_generated_code_are_refused() {
    for bad in [
        "class",
        "int",
        "namespace",
        "fun",
        "val",
        "func",
        "let",
        "main",
        "std",
        "tpp",
        "parts",
        "device",
        "store",
        "claim",
        "app",
        "runner",
    ] {
        let e = part(bad).unwrap_or_else(|| panic!("{bad} was accepted"));
        assert!(
            e.contains(bad) && (e.contains("word of C") || e.contains("generated code uses")),
            "{e}"
        );
    }
}

#[test]
fn two_parts_that_become_one_identifier_are_refused() {
    let y = format!(
        "{HEAD}  a-b:\n    part: led\n    pin: 4\n    safe: \"off\"\n  a_b:\n    part: led\n    pin: 5\n    safe: \"off\"\n"
    );
    let e = read("t.yaml", &y).expect_err("refused").to_string();
    assert!(
        e.contains("t.yaml:")
            && e.contains("wiring.a_b")
            && e.contains("a-b")
            && e.contains("both would be"),
        "{e}"
    );
}

#[test]
fn the_project_the_board_the_framework_and_the_settings_follow_the_rule() {
    let with = |from: &str, to: &str| {
        read(
            "t.yaml",
            &format!("{HEAD}  led:\n    part: led\n    pin: 4\n    safe: \"off\"\n")
                .replace(from, to),
        )
        .err()
        .map(|e| e.to_string())
    };
    assert!(
        with("name: x", "name: class")
            .expect("refused")
            .contains("name must be")
    );
    assert!(with("name: x", "name: _x").is_some());
    assert!(with("name: x", "name: X").is_some());
    assert!(with("name: x", &format!("name: {}", "x".repeat(40))).is_some());
    assert!(
        with("board: esp32s3", "board: \"a b\"")
            .expect("refused")
            .contains("build.board")
    );
    assert!(with("board: esp32s3", "board: \"../x\"").is_some());
    assert!(
        with("framework: esp-idf", "framework: \"x\\\"y\"")
            .expect("refused")
            .contains("build.framework")
    );
    let s = |n: &str| {
        read(
            "t.yaml",
            &format!(
                "{HEAD}  led:\n    part: led\n    pin: 4\n    safe: \"off\"\ndevice_service: true\nsettings:\n  {n}: 1\n"
            ),
        )
        .err()
        .map(|e| e.to_string())
    };
    assert_eq!(s("brightness"), None);
    assert!(s("\"a\\\"b\"").expect("refused").contains("settings."));
    assert!(s("class").is_some());
}

#[test]
fn the_proto_path_cannot_carry_code() {
    let with = |p: &str| {
        read(
            "t.yaml",
            &format!("{HEAD}  led:\n    part: led\n    pin: 4\n    safe: \"off\"\n")
                .replace("proto: x.proto", &format!("proto: {p}")),
        )
        .err()
        .map(|e| e.to_string())
    };
    assert_eq!(with("proto/x.proto"), None);
    for bad in [
        "\"../x.proto\"",
        "\"/etc/x.proto\"",
        "\"a\\\"b.proto\"",
        "\"a b.proto\"",
    ] {
        assert!(with(bad).expect("refused").contains("proto"), "{bad}");
    }
}

#[test]
fn problem_says_why() {
    assert!(problem(Kind::Part, "2x").expect("why").contains("letter"));
    assert!(
        problem(Kind::Part, "x y")
            .expect("why")
            .contains("character")
    );
    assert_eq!(problem(Kind::Word, "esp-idf"), None);
}
