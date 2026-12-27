//! Tests of what cannot be a setting, and of the size of all settings together.

use crate::emit_model::Proj;
use crate::emit_settings::add;
use crate::settings_tests::{field, read, refused};

#[test]
fn what_a_setting_cannot_be_is_refused() {
    for t in ["string", "uint32", "double", "message"] {
        refused(field("a1", 1, t, &[]), "", &format!("its type is {t}"));
    }
    for c in ["repeated", "map"] {
        let mut f = field("a1", 1, "int32", &[]);
        f.cardinality = c.into();
        refused(f, "", "a setting is one value");
    }
    let mut f = field("a1", 1, "int32", &[]);
    (f.cardinality, f.oneof) = ("optional".into(), "choice".into());
    refused(f, "", "not in a oneof");
    let mut f = field("a1", 1, "int32", &[]);
    (f.cardinality, f.oneof) = ("optional".into(), "_a1".into());
    assert!(
        read(vec![f], "  a1: 0\n").is_ok(),
        "the word optional makes this one"
    );
    refused(field("a1", 1, "bytes", &[]), "", "max_len");
    refused(
        field("a1", 1, "bytes", &[0x7a, 2, 0x18, 17]),
        "",
        "at most 16",
    );
    refused(
        field("a1", 1, "int32", &[0x1a, 2, 0x30, 5]),
        "",
        "only gte, gt, lte and lt",
    ); // in: [5]
    refused(
        field("a1", 1, "int32", &[0x1a, 5, 0x18]),
        "",
        "cannot be read",
    ); // cut
    refused(
        field("a1", 1, "int32", &[0x1a, 4, 0x18, 1, 0x28, 2]),
        "",
        "has no value",
    );
    refused(
        field("a1", 1, "enum", &[0x82, 1, 2, 0x20, 1]),
        "",
        "follow each other",
    ); // not_in: 1
    refused(
        field("class", 1, "bool", &[]),
        "",
        "the name cannot be used",
    );
}

#[test]
fn more_than_the_store_holds_is_refused() {
    let many = |n: i32| {
        (100..100 + n)
            .map(|i| field(&format!("b{i}"), i, "bytes", &[0x7a, 2, 0x18, 16]))
            .collect()
    };
    assert_eq!(read(many(12), "").expect("228 bytes").len(), 12);
    let e = read(many(13), "").expect_err("247 bytes");
    assert!(e.contains("13 fields of up to 247 bytes"), "{e}");
}

#[test]
fn a_base_of_another_shape_is_an_error() {
    for claim in [true, false] {
        assert!(add("no base".into(), &Proj::default(), &[], claim).is_err());
    }
}
