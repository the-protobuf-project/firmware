//! Tests of `fw key new` and of a build that has no key.

use crate::args::{Cmd, parse};
use crate::call::Say;
use crate::fsx::Scratch;
use crate::key::{FILE, new, ready};
use crate::testutil::temp;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Runs the command on this folder.
fn run(project: &Path) -> Result<i32, String> {
    let words = ["key", "new", "--project"].map(str::to_owned);
    let mut words = words.to_vec();
    words.push(project.display().to_string());
    new(&parse(&words).expect("parses"))
}

/// A project folder with this .gitignore.
fn project(name: &str, ignore: Option<&str>) -> Scratch {
    let p = temp(name);
    fs::write(p.0.join("firmware.yaml"), "firmware: v1\n").expect("writes");
    if let Some(text) = ignore {
        fs::write(p.0.join(".gitignore"), text).expect("writes");
    }
    p
}

#[test]
fn the_key_is_64_hex_digits_that_only_the_owner_reads_and_no_two_are_the_same() {
    let (a, b) = (project("key-a", None), project("key-b", None));
    assert_eq!(run(&a.0), Ok(0));
    assert_eq!(run(&b.0), Ok(0));
    let text = |p: &Path| fs::read_to_string(p.join(FILE)).expect("reads");
    let one = text(&a.0);
    assert_eq!(one.len(), 65);
    assert!(one.trim_end().bytes().all(|c| c.is_ascii_hexdigit()));
    assert!(one != text(&b.0), "two keys are the same");
    let mode = fs::metadata(a.0.join(FILE))
        .expect("is there")
        .permissions();
    assert_eq!(mode.mode() & 0o777, 0o600);
}

#[test]
fn an_old_key_is_never_replaced() {
    let p = project("key-old", None);
    fs::write(p.0.join(FILE), "old").expect("writes");
    let e = run(&p.0).expect_err("refuses");
    assert!(e.contains("never replaces a key"), "{e}");
    assert_eq!(fs::read_to_string(p.0.join(FILE)).expect("reads"), "old");
}

#[test]
fn git_is_told_to_leave_the_key_alone_unless_it_was() {
    for (name, old, adds) in [
        ("key-git-none", None, true),
        ("key-git-other", Some("build/"), true),
        ("key-git-back", Some("*.local\n!link-key.local\n"), true),
        ("key-git-all", Some("build/\n*.local\n"), false),
        ("key-git-own", Some("link-key.local\n"), false),
    ] {
        let p = project(name, old);
        assert_eq!(run(&p.0), Ok(0));
        let now = fs::read_to_string(p.0.join(".gitignore")).expect("reads");
        assert_eq!(now != old.unwrap_or_default(), adds, "{name}: {now}");
        assert!(now.starts_with(old.unwrap_or_default()), "{name}: {now}");
        assert!(
            !adds || now.ends_with("\nlink-key.local\n"),
            "{name}: {now}"
        );
    }
}

#[test]
fn it_needs_a_project_and_takes_no_other_word() {
    let e = run(&temp("key-empty").0).expect_err("no project");
    assert!(e.contains("has no firmware.yaml"), "{e}");
    let of = |w: &[&str]| parse(&w.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
    assert_eq!(of(&["key", "new"]).expect("parses").cmd, Cmd::KeyNew);
    for bad in [
        &["key"][..],
        &["key", "show"],
        &["key", "new", "--release"],
        &["key", "new", "--runtime", "x"],
    ] {
        assert!(of(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn a_build_with_encryption_and_no_key_names_the_command() {
    let p = project("key-build", None);
    let check = |on| ready(&p.0, &p.0.join("build/b"), on, &mut Say::new(false));
    assert_eq!(check(false), Ok(()));
    let e = check(true).expect_err("no key");
    assert!(
        e.contains(&format!("fw key new --project {}", p.0.display())),
        "{e}"
    );
    run(&p.0).expect("makes");
    assert_eq!(check(true), Ok(()));
}

/// Makes build folders with and without the C file of the key.
fn built(p: &Path) {
    for (dir, file) in [
        ("build/a", "link_key.c"),
        ("build/b", "link_key.c"),
        ("build/backup", "flash.bin"),
        (".pio/build/esp32s3", "link_key.c"),
    ] {
        crate::testutil::put(&p.join(dir).join(file), "x");
    }
}

#[test]
fn a_build_without_encryption_leaves_no_folder_that_holds_the_key() {
    let p = project("key-off", None);
    let is = |d: &str| p.0.join(d).exists();
    let go = |on| ready(&p.0, &p.0.join("build/a"), on, &mut Say::new(false));
    built(&p.0);
    assert_eq!(go(false), Ok(()));
    assert!(
        !is("build/a") && is("build/b") && is(".pio/build/esp32s3"),
        "without config/ the other builds have a key of their own right"
    );
    fs::create_dir(p.0.join("config")).expect("makes");
    built(&p.0);
    fs::write(p.0.join(FILE), "k").expect("writes");
    assert_eq!(go(true), Ok(()));
    assert!(is("build/a") && is("build/b"), "encryption is on");
    assert_eq!(go(false), Ok(()));
    assert!(!is("build/a") && !is("build/b") && !is(".pio/build/esp32s3"));
    assert!(
        is("build/backup") && p.0.join(FILE).is_file(),
        "a saved flash and the key itself stay"
    );
}

#[test]
fn a_new_key_removes_what_was_built_with_the_old_one() {
    let p = project("key-again", None);
    fs::create_dir(p.0.join("config")).expect("makes");
    built(&p.0);
    assert_eq!(run(&p.0), Ok(0));
    assert!(!p.0.join(".pio/build/esp32s3").exists() && p.0.join("build/backup").exists());
}
