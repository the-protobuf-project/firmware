//! The words that must not be in the source of fw. The vendor programs fw can
//! call are the variants of two enums, so nothing outside the design's allow-list
//! can be built; this test also scans the source for the words of the banned list.

use std::fs;
use std::path::Path;

/// Words of the commands that erase, burn or force. They never appear in fw's source.
const BANNED: &[&str] = &[
    "espefuse",
    "espsecure",
    "--force",
    "erase",
    "efuse",
    "burn",
    "--no-stub",
    "write_flash",
    "write-flash",
];

/// The files that may name the words (the tests that look for them, and the one message that tells a person how to put a backup back).
const MAY: &[&str] = &[
    "banned_tests.rs",
    "flash_write.rs",
    "flash_tests.rs",
    "flash_run_tests.rs",
    "fakes.rs",
    "flash_arduino_tests.rs",
    "flash_empty_tests.rs",
    "flash_fail_tests.rs",
];

#[test]
fn the_source_has_no_word_of_the_banned_list() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = 0;
    for e in fs::read_dir(&src).expect("read src") {
        let p = e.expect("entry").path();
        let name = p.file_name().expect("name").to_string_lossy().into_owned();
        if !name.ends_with(".rs") || MAY.contains(&name.as_str()) {
            continue;
        }
        seen += 1;
        // "refuse" holds the letters of "efuse"; the word is not the program.
        let text = fs::read_to_string(&p)
            .expect("read")
            .to_ascii_lowercase()
            .replace("refuse", "");
        for w in BANNED {
            assert!(!text.contains(w), "{name} contains the banned word {w}");
        }
    }
    assert!(seen > 20, "the scan looked at {seen} files");
}

#[test]
fn esptool_writes_in_one_place_only_and_idf_py_never() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for e in fs::read_dir(&src).expect("read src") {
        let p = e.expect("entry").path();
        let name = p.file_name().expect("name").to_string_lossy().into_owned();
        let text = fs::read_to_string(&p).unwrap_or_default();
        if name != "banned_tests.rs" {
            found.extend(vec![name; text.matches(".image(").count()]);
        }
    }
    assert_eq!(found, ["flash_write.rs"]);
    let verbs = fs::read_to_string(src.join("idf_entry.rs")).expect("read");
    let body = verbs.split("pub enum IdfVerb {").nth(1).expect("the enum");
    let names: Vec<&str> = body
        .lines()
        .map(str::trim)
        .take_while(|l| *l != "}")
        .filter(|l| !l.is_empty() && !l.starts_with("///"))
        .collect();
    assert_eq!(names, ["Monitor,"], "idf.py only shows the console");
}

#[test]
fn flash_write_names_a_restore_only_as_text_for_a_person() {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/flash_write.rs"))
        .expect("read");
    for w in ["espefuse", "espsecure", "--force", "erase", "efuse", "burn"] {
        assert!(
            !text.to_ascii_lowercase().replace("refuse", "").contains(w),
            "{w}"
        );
    }
    assert!(text.contains("write_flash") && text.contains("fw has no restore command"));
}
