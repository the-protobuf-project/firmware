//! Tests of the manifest reader: what each line gives, and each error with its line.

use crate::arduino_lines::parse;
use crate::arduino_manifest::Root;
use crate::fakes_arduino::MANIFEST;

#[test]
fn every_kind_of_line_is_read() {
    let m = parse("m.txt", MANIFEST).expect("reads");
    let names: Vec<&str> = m.libraries.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["tpp_link", "tpp_firmware", "tpp_device", "nanopb"]);
    assert_eq!(m.flags, ["-DA=1", "-DB=\\\"x.h\\\""]);
    assert_eq!(m.options, ["USBMode=hwcdc", "CDCOnBoot=cdc"]);
    assert_eq!(m.stack, Some(9000));
    let star = &m.libraries[0].copies[1];
    assert_eq!(
        (
            star.line,
            star.from.as_str(),
            star.ext.as_deref(),
            star.to.as_str()
        ),
        (4, "link/src", Some("c"), "tpp")
    );
    assert_eq!(m.libraries[3].copies[0].root, Root::Nanopb);
    assert_eq!(m.libraries[1].copies[0].root, Root::Runtime);
}

#[test]
fn a_library_starts_at_the_runtime_root_again() {
    let m = parse(
        "m",
        "library a\nroot nanopb\ncopy x.h x.h\nlibrary b\ncopy y/*.h ./\n",
    );
    let m = m.expect("reads");
    let c = &m.libraries[1].copies[0];
    assert_eq!((c.root, c.to.as_str()), (Root::Runtime, ""));
}

#[test]
fn each_bad_line_is_refused_with_its_number() {
    for (line, want) in [
        ("copy ../x.c x.c", "with no `..`"),
        ("copy a/../../x.c x.c", "with no `..`"),
        ("copy /etc/x.c x.c", "relative path"),
        ("copy a.c ../a.c", "with no `..`"),
        ("copy a.c /a.c", "relative path"),
        ("copy a/*.c ../", "with no `..`"),
        ("copy a//b.c b.c", "relative path"),
        ("copy a\\b.c b.c", "relative path"),
        ("copy a/*.c b", "ends in /"),
        ("copy a.c b/", "must be a file"),
        ("copy a/*.txt b/", "stands only at the end"),
        ("copy a/*/b.c b.c", "stands only at the end"),
        ("copy a.c", "copy FROM TO"),
        ("copy a.c b.c c.c", "copy FROM TO"),
        ("root home", "root runtime, or root nanopb"),
        ("library one", "is there already"),
        ("library ONE", "is there already"),
        ("library ../x", "no name of a library"),
        ("flag DA", "flag -TEXT"),
        ("flag -DA -DB", "flag -TEXT"),
        ("board USBMode", "KEY=VALUE"),
        ("board A=1,B=2", "KEY=VALUE"),
        ("stack many", "2048 to 262144"),
        ("stack 100", "2048 to 262144"),
        ("move a b", "unknown word `move`"),
        ("Library x", "unknown word `Library`"),
    ] {
        let e = parse("m.txt", &format!("library one\n\n{line}\n")).expect_err(line);
        assert!(e.starts_with("fw: m.txt:3: "), "{line}: {e}");
        assert!(e.contains(want), "{line}: {e}");
    }
    for twice in ["board A=1\nboard A=2", "stack 4096\nstack 4096"] {
        let e = parse("m.txt", twice).expect_err(twice);
        assert!(e.contains("m.txt:2:") && e.contains("already"), "{e}");
    }
    for early in ["copy a.c a.c", "root nanopb"] {
        let e = parse("m.txt", early).expect_err(early);
        assert!(e.contains("before any `library`"), "{e}");
    }
}
