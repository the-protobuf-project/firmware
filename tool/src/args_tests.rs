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
    assert!(bad(&["frobnicate"]).contains("unknown command"));
    assert!(bad(&["generate", "--chek"]).contains("unknown flag"));
    assert!(bad(&["generate", "stray"]).contains("unexpected argument"));
    assert!(bad(&["generate", "--project"]).contains("needs a value"));
    assert!(bad(&["check", "--check"]).contains("not valid here"));
    assert!(bad(&["generate", "--check=yes"]).contains("not valid here"));
    assert!(bad(&["generate", "--check", "--update-lock"]).contains("cannot go with"));
    assert!(bad(&["help", "--protoc", "x"]).contains("unknown flag"));
}

#[test]
fn build_flash_and_watch_flags() {
    let a = parse(&strings(&[
        "build",
        "--build",
        "esp32s3-esp-idf",
        "--image",
        "--release",
        "--cmake",
        "c",
    ]))
    .expect("build");
    assert_eq!(
        (a.cmd, a.build.as_deref(), a.image, a.release),
        (Cmd::Build, Some("esp32s3-esp-idf"), true, true)
    );
    assert_eq!(a.flags["cmake"], "c");
    let a = parse(&strings(&[
        "flash",
        "--port=/dev/x",
        "--dry-run",
        "--yes",
        "--lose-owner-and-settings",
        "--esptool",
        "e",
    ]))
    .expect("flash");
    assert_eq!(
        (a.cmd, a.port.as_deref(), a.dry_run, a.yes, a.lose),
        (Cmd::Flash, Some("/dev/x"), true, true, true)
    );
    let a = parse(&strings(&["watch", "--dry-run", "--port", "p"])).expect("watch");
    assert_eq!((a.cmd, a.dry_run, a.yes), (Cmd::Watch, true, false));
}

#[test]
fn flags_that_do_not_belong_to_a_command_are_refused() {
    let bad = |a: &[&str]| parse(&strings(a)).expect_err("must be refused");
    assert!(bad(&["build", "--yes"]).contains("not valid here"));
    assert!(bad(&["build", "--lose-owner-and-settings"]).contains("not valid here"));
    assert!(bad(&["build", "--port", "p"]).contains("unknown flag"));
    assert!(bad(&["generate", "--dry-run"]).contains("not valid here"));
    assert!(bad(&["watch", "--yes"]).contains("not valid here"));
    assert!(bad(&["watch", "--release"]).contains("not valid here"));
    assert!(bad(&["flash", "--image"]).contains("not valid here"));
    assert!(bad(&["flash", "--port"]).contains("needs a value"));
    assert!(bad(&["check", "--build", "x"]).contains("unknown flag"));
}
