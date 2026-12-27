//! Tests of reading the find: block and of the errors about it.

use crate::find_tests::here;

/// Reads the find test file with its find: block replaced.
fn read_with(find: &str) -> Result<crate::model::Wiring, String> {
    let base = std::fs::read_to_string(here("testdata/find/firmware.yaml")).expect("reads");
    let cut = base.find("find:").expect("has a block");
    crate::read::read("f.yaml", &format!("{}{find}", &base[..cut])).map_err(|e| e.to_string())
}

#[test]
fn bad_blocks_are_named() {
    assert!(
        read_with("find:\n  name: \"a\\\"b\"\n")
            .expect_err("quote")
            .contains("find.name")
    );
    let long = format!("find:\n  name: {}\n", "x".repeat(30));
    assert!(read_with(&long).expect_err("long").contains("find.name"));
    assert!(
        read_with("find:\n  apple: true\n")
            .expect_err("no name")
            .contains("find.name")
    );
    assert!(
        read_with("find:\n  name: A\n  anroid: true\n")
            .expect_err("typo")
            .contains("android")
    );
    let fp = "find:\n  name: A\n  android: false\n  fast_pair: x.local\n";
    assert!(
        read_with(fp)
            .expect_err("fast pair")
            .contains("Fast Pair is for Android")
    );
}

#[test]
fn apple_and_android_can_be_left_out() {
    let w = read_with("find:\n  name: A\n  apple: false\n").expect("reads");
    let p = crate::find_plan::plan(&w, "x/firmware.yaml")
        .expect("plans")
        .expect("has a plan");
    let names: Vec<String> = crate::find_out::files(&p, "s", "//")
        .into_iter()
        .map(|f| f.0)
        .collect();
    assert_eq!(names, ["s.find.h", "s.find.kt"]);
    assert_eq!(p.adv().len(), 21);
}

#[test]
fn a_bad_model_id_is_refused() {
    let dir = here("testdata/find/firmware.yaml");
    for (file, want) in [
        ("badmodel.fake.txt", "must be 6 hex digits"),
        ("nomodel.fake.txt", "has no model_id line"),
    ] {
        let w = read_with(&format!("find:\n  name: A\n  fast_pair: {file}\n")).expect("reads");
        let e = crate::find_plan::plan(&w, &dir).expect_err("must fail");
        assert!(e.contains(want), "{e}");
        assert!(!e.contains("NOT-A-REAL-KEY"), "{e}");
    }
}
