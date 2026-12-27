//! Tests of the command line.

use crate::args::{Cmd, parse};
use crate::testutil::strings;
use std::path::PathBuf;

#[test]
fn generate_with_flags() {
    let a = parse(&strings(&[
        "generate",
        "--project",
        "p",
        "--check",
        "--protoc=/x/protoc",
        "--python",
        "py",
    ]))
    .expect("parses");
    assert_eq!(a.cmd, Cmd::Generate);
    assert_eq!(a.project, PathBuf::from("p"));
    assert!(a.check && !a.update_lock && !a.release);
    assert_eq!(a.flags["protoc"], "/x/protoc");
    assert_eq!(a.flags["python"], "py");
}

#[test]
fn defaults_and_help() {
    assert_eq!(parse(&[]).expect("help").cmd, Cmd::Help);
    assert_eq!(
        parse(&strings(&["--version"])).expect("version").cmd,
        Cmd::Version
    );
    let a = parse(&strings(&["check", "--release"])).expect("check");
    assert_eq!(
        (a.cmd, a.release, a.project),
        (Cmd::Check, true, PathBuf::from("."))
    );
}

#[test]
fn strict_errors() {
    let bad = |a: &[&str]| parse(&strings(a)).expect_err("must be refused");
    assert!(bad(&["build"]).contains("unknown command"));
    assert!(bad(&["generate", "--chek"]).contains("unknown flag"));
    assert!(bad(&["generate", "stray"]).contains("unexpected argument"));
    assert!(bad(&["generate", "--project"]).contains("needs a value"));
    assert!(bad(&["check", "--check"]).contains("not valid here"));
    assert!(bad(&["generate", "--check=yes"]).contains("not valid here"));
    assert!(bad(&["generate", "--check", "--update-lock"]).contains("cannot go with"));
    assert!(bad(&["help", "--protoc", "x"]).contains("unknown flag"));
}
