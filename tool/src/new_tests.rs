//! Tests of `fw new`. The ones that generate need the tools, like generate_tests.rs; without them they print why and pass.

use crate::args::{Args, parse};
use crate::find::{Where, find};
use crate::fsx::files;
use crate::generate::{self, NEEDS};
use crate::new::run;
use crate::testutil::{put, strings, temp};
use std::fs;
use std::path::Path;

/// Reads the real environment, without the runtime checkout. The scratch folder is one for each thread, because the tests run side by side.
pub(crate) fn env(n: &str) -> Option<String> {
    if n == "TPP_SCRATCH" {
        let id = format!(
            "fw-new-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        );
        return Some(std::env::temp_dir().join(id).display().to_string());
    }
    std::env::var(n).ok().filter(|_| n != "TPP_RUNTIME")
}

/// The arguments of `fw new` for the folder p.
pub(crate) fn new(name: &str, p: &Path, more: &[&str]) -> Args {
    let mut v = strings(&["new", name, "--project", p.to_str().expect("utf8")]);
    v.extend(strings(more));
    parse(&v).expect("parses")
}

/// True when the generators can run here; otherwise prints why.
pub(crate) fn have_tools() -> bool {
    let w = Where {
        project: Path::new("."),
        exe_dir: None,
        env: &env,
    };
    find(NEEDS, &Default::default(), &w)
        .map_err(|e| println!("SKIPPED: the generators are not all found here:\n{e}"))
        .is_ok()
}

/// Runs `fw generate` with these flags in p.
pub(crate) fn again(p: &Path, more: &[&str]) -> Result<i32, String> {
    let mut v = strings(&["generate", "--project", p.to_str().expect("utf8")]);
    v.extend(strings(more));
    generate::run(&parse(&v).expect("parses"), None, &env)
}

#[test]
fn a_bad_wish_writes_nothing() {
    let t = temp("new-bad");
    let p = t.0.join("x");
    for (name, more, says) in [
        ("Lamp", &[][..], "lower-case letters"),
        ("class", &[], "not a word of C"),
        ("led", &[], "cannot be `led`"),
        ("lamp", &["--board", "pico"], "--board is one of esp32s3"),
        (
            "lamp",
            &["--language", "rust"],
            "--language is one of cpp, c",
        ),
        (
            "lamp",
            &["--framework", "zephyr"],
            "--framework is one of esp-idf, arduino",
        ),
    ] {
        let e = run(&new(name, &p, more), None, &|_| None).expect_err(says);
        assert!(e.contains(says) && !e.contains(":1:"), "{e}");
        assert!(!p.exists(), "{name}");
    }
    assert!(parse(&strings(&["new", "a", "b"])).is_err());
    let none = parse(&strings(&["new"])).expect("parses");
    assert!(
        run(&none, None, &|_| None)
            .expect_err("no name")
            .contains("needs a name")
    );
}

#[test]
fn a_folder_with_something_in_it_is_left_alone() {
    let t = temp("new-full");
    put(&t.0.join("mine.txt"), "x");
    let e = run(&new("lamp", &t.0, &[]), None, &env).expect_err("refused");
    assert!(e.contains("not empty"), "{e}");
    assert_eq!(files(&t.0).expect("listed").len(), 1);
}

#[test]
fn without_the_tools_the_files_of_the_owner_are_there_and_the_message_says_how_to_go_on() {
    let t = temp("new-bare");
    let p = t.0.join("lamp");
    let e = run(&new("lamp", &p, &[]), None, &|_| None).expect_err("no tools");
    assert!(e.contains("fw generate --update-lock --project"), "{e}");
    for f in [
        "firmware.yaml",
        "app/app.hpp",
        "proto/lamp/v1/lamp.proto",
        "link.yaml",
        "config/usb.ini",
        "config/bluetooth.ini",
        "config/encryption.ini",
        "config/device.ini",
        "test/lamp_test.cpp",
        "README.md",
        ".gitignore",
    ] {
        let text = fs::read_to_string(p.join(f)).expect(f);
        assert!(!text.contains("@NAME@") && !text.contains("@CAMEL@"), "{f}");
    }
}

#[test]
fn gitignore_covers_the_builds_and_not_the_generated_folder_build() {
    let text = include_str!("../template/project/gitignore");
    assert!(text.lines().any(|l| l == "/build/"), "{text}");
    assert!(
        !text.lines().any(|l| l == "build/"),
        "gen/build/ is committed"
    );
}

#[test]
fn a_new_project_is_current_and_an_edit_of_config_leaves_it_so() {
    if !have_tools() {
        return;
    }
    for (name, more) in [("lamp", &[][..]), ("my_lamp", &["--language", "c"])] {
        let t = temp("new-real");
        let p = t.0.join(name);
        assert_eq!(run(&new(name, &p, more), None, &env), Ok(0));
        assert_eq!(again(&p, &["--check"]), Ok(0));
        let before = files(&p).expect("listed");
        put(&p.join("app/mine.txt"), "x");
        let ini = p.join("config/bluetooth.ini");
        let text = fs::read_to_string(&ini).expect("read");
        put(
            &ini,
            &text.replace("enabled = no\n", "enabled = switchable\n"),
        );
        assert_eq!(
            again(&p, &["--check"]),
            Ok(0),
            "a value of config/ is in no generated file"
        );
        assert_eq!(again(&p, &[]), Ok(0));
        assert_eq!(files(&p).expect("listed").len(), before.len() + 1);
        assert!(
            fs::read_to_string(&ini)
                .expect("read")
                .contains("switchable\n"),
            "an owner file stays"
        );
        put(&ini, "[bluetooth]\nenabled = maybe\nstart_with = usb\n");
        assert_eq!(again(&p, &["--check"]), Ok(1));
        put(&ini, &text);
        put(&p.join("platformio.ini"), "[platformio]\n");
        assert_eq!(again(&p, &["--check"]), Ok(1));
        assert!(
            again(&p, &[])
                .expect_err("not ours")
                .contains("platformio.ini")
        );
    }
}

#[test]
fn arduino_has_no_platformio_ini_and_no_config() {
    if !have_tools() {
        return;
    }
    let t = temp("new-arduino");
    let p = t.0.join("lamp");
    assert_eq!(
        run(&new("lamp", &p, &["--framework", "arduino"]), None, &env),
        Ok(0)
    );
    assert!(p.join("gen/firmware/lamp.ino").is_file());
    assert!(!p.join("platformio.ini").exists() && !p.join("config").exists());
    assert_eq!(again(&p, &["--check"]), Ok(0));
}
