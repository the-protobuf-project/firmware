//! Tests of tool finding, with fake tools in a temporary folder.

use crate::find::{Where, find};
use crate::testutil::{exe, put, temp};
use std::collections::BTreeMap;
use std::path::Path;

/// Finds protoc-gen-link and nanopb with the given flags and variables.
fn look(
    project: &Path,
    exe_dir: Option<&Path>,
    flags: &[(&str, &str)],
    env: &[(&str, &str)],
) -> Result<crate::find::Tools, String> {
    let env: BTreeMap<String, String> = env
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let get = move |n: &str| env.get(n).cloned();
    let flags = flags
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    find(
        &["protoc-gen-link", "nanopb-dir", "python"],
        &flags,
        &Where {
            project,
            exe_dir,
            env: &get,
        },
    )
}

/// Makes a fake nanopb folder.
fn nanopb(at: &Path) {
    put(&at.join("generator/nanopb_generator.py"), "");
}

#[test]
fn flag_beats_variable_beats_usual_place() {
    let t = temp("order");
    let (a, b, c) = (
        t.0.join("a-link"),
        t.0.join("b-link"),
        t.0.join("exe/protoc-gen-link"),
    );
    [&a, &b, &c].iter().for_each(|p| exe(p));
    let nano = t.0.join("nano");
    nanopb(&nano);
    let flags = [
        ("protoc-gen-link", a.to_str().expect("utf8")),
        ("nanopb-dir", nano.to_str().expect("utf8")),
    ];
    let env = [
        ("TPP_PROTOC_GEN_LINK", b.to_str().expect("utf8")),
        ("TPP_PYTHON", a.to_str().expect("utf8")),
    ];
    let exe_dir = t.0.join("exe");
    let got = look(&t.0, Some(&exe_dir), &flags, &env).expect("found");
    assert_eq!(got.get("protoc-gen-link"), Some(a.as_path()));
    let got = look(&t.0, Some(&exe_dir), &flags[1..], &env).expect("found");
    assert_eq!(got.get("protoc-gen-link"), Some(b.as_path()));
    let got = look(&t.0, Some(&exe_dir), &flags[1..], &env[1..]).expect("found");
    assert_eq!(
        got.get("protoc-gen-link"),
        Some(c.as_path()),
        "beside fw itself"
    );
}

#[test]
fn usual_places_above_the_project_and_beside_nanopb() {
    let t = temp("usual");
    let project = t.0.join("repo/examples/blink");
    nanopb(&t.0.join("repo/.toolchains/nanopb"));
    exe(&t.0.join("repo/.toolchains/nanopb-venv/bin/python"));
    let got = find(
        &["nanopb-dir", "python"],
        &BTreeMap::new(),
        &Where {
            project: &project,
            exe_dir: None,
            env: &|_| None,
        },
    )
    .expect("found");
    assert!(
        got.get("nanopb-dir")
            .is_some_and(|p| p.ends_with(".toolchains/nanopb"))
    );
    assert!(
        got.get("python")
            .is_some_and(|p| p.ends_with("nanopb-venv/bin/python"))
    );
}

#[test]
fn missing_tool_says_what_why_and_which_variable() {
    let t = temp("missing");
    let e = look(&t.0, None, &[], &[("PATH", "")]).expect_err("nothing is there");
    assert!(e.contains("protoc-gen-link is missing"), "{e}");
    assert!(e.contains("Link's protoc plugin"), "{e}");
    assert!(
        e.contains("TPP_PROTOC_GEN_LINK") && e.contains("--protoc-gen-link"),
        "{e}"
    );
    assert!(
        e.contains("TPP_NANOPB_DIR"),
        "every missing tool is named: {e}"
    );
    assert_eq!(e.lines().count(), 3, "one line for each: {e}");
}

#[test]
fn a_bad_flag_or_variable_is_not_skipped() {
    let t = temp("bad");
    let plain = t.0.join("plain");
    put(&plain, "not a program");
    exe(&t.0.join("exe/protoc-gen-link"));
    let exe_dir = t.0.join("exe");
    let e = look(
        &t.0,
        Some(&exe_dir),
        &[("protoc-gen-link", plain.to_str().expect("utf8"))],
        &[],
    )
    .expect_err("refused");
    assert!(
        e.contains("--protoc-gen-link is") && e.contains("an executable file"),
        "{e}"
    );
    let e = look(
        &t.0,
        Some(&exe_dir),
        &[],
        &[("TPP_NANOPB_DIR", t.0.to_str().expect("utf8"))],
    )
    .expect_err("refused");
    assert!(
        e.contains("TPP_NANOPB_DIR is") && e.contains("generator/nanopb_generator.py"),
        "{e}"
    );
}

#[test]
fn optional_runtime_may_be_absent() {
    let t = temp("runtime");
    let none = find(
        &["runtime"],
        &BTreeMap::new(),
        &Where {
            project: &t.0,
            exe_dir: None,
            env: &|_| None,
        },
    )
    .expect("optional");
    assert!(none.get("runtime").is_none());
}
