//! Tests of the file helpers.

use crate::fsx::{copy_tree, diff, files};
use crate::testutil::{put, temp};

#[test]
fn copy_and_diff() {
    let t = temp("fsx");
    put(&t.0.join("a/x/one.txt"), "1");
    put(&t.0.join("a/two.txt"), "2");
    copy_tree(&t.0.join("a"), &t.0.join("b")).expect("copied");
    assert_eq!(files(&t.0.join("b")).expect("listed").len(), 2);
    assert!(
        diff(&t.0.join("a"), &t.0.join("b"), "gen/")
            .expect("compared")
            .is_empty()
    );
    put(&t.0.join("b/two.txt"), "changed");
    put(&t.0.join("b/new.txt"), "n");
    std::fs::remove_file(t.0.join("b/x/one.txt")).expect("removed");
    let d = diff(&t.0.join("a"), &t.0.join("b"), "gen/").expect("compared");
    assert_eq!(d.len(), 3, "{d:?}");
    assert!(d.iter().any(|l| l.starts_with("gen/two.txt: differs")));
    assert!(d.iter().any(|l| l.starts_with("gen/new.txt: extra")));
    assert!(d.iter().any(|l| l.starts_with("gen/x/one.txt: missing")));
}

#[test]
fn a_missing_folder_is_empty() {
    let t = temp("fsx-none");
    assert!(files(&t.0.join("nope")).expect("listed").is_empty());
}
