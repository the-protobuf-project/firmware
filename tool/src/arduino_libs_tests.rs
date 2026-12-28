//! Tests of the owner's Arduino libraries: where they are found, and what a missing one says.

use crate::fakes_arduino::Ax;
use crate::testutil::put;
use std::fs;
use std::os::unix::fs::symlink;

/// A world whose project lists these libraries.
fn listing(name: &str, libraries: &str) -> Ax {
    let ax = Ax::new(name);
    ax.yaml(
        "name: blink\n",
        &format!("name: blink\nlibraries: {libraries}\n"),
    );
    ax
}

#[test]
fn the_project_comes_first_then_the_core_then_the_named_folder() {
    let mut ax = listing("ll-order", "[Preferences, Dial, Extra]");
    let extra = ax.at("extra").display().to_string();
    ax.vars.insert("TPP_ARDUINO_LIBRARIES", extra);
    put(&ax.fx.project.join("libraries/Dial/Dial.h"), "project");
    put(&ax.at("extra/Dial/Dial.h"), "extra");
    put(&ax.at("extra/Extra/src/Extra.h"), "extra");
    put(&ax.at("extra/Extra/.git/config"), "x");
    put(&ax.at("extra/NotListed/NotListed.h"), "x");
    ax.built();
    let dial = fs::read_to_string(ax.out("libraries/Dial/Dial.h")).expect("read");
    assert_eq!(dial, "project");
    assert!(ax.out("libraries/Extra/src/Extra.h").is_file());
    for no in ["Preferences", "NotListed", "Extra/.git"] {
        assert!(!ax.out("libraries").join(no).exists(), "{no}");
    }
    // The project's own library wins over the core's.
    put(
        &ax.fx.project.join("libraries/Preferences/Preferences.h"),
        "mine",
    );
    ax.built();
    assert!(ax.out("libraries/Preferences/Preferences.h").is_file());
}

#[test]
fn each_missing_library_says_how_to_get_it() {
    let ax = listing("ll-missing", "[Servo, preferences]");
    let e = ax.refused(&[]);
    for want in [
        "`Servo` of firmware.yaml was not found",
        "fw does not download libraries",
        "libraries/Servo`",
        "TPP_ARDUINO_LIBRARIES",
        "There is `Preferences`",
    ] {
        assert!(e.contains(want), "{want} in {e}");
    }
    assert_eq!(e.lines().count(), 2, "{e}");
}

#[test]
fn a_folder_that_is_no_library_and_a_link_inside_one_are_refused() {
    let ax = listing("ll-bad", "[Dial]");
    put(&ax.fx.project.join("libraries/Dial/readme.txt"), "x");
    assert!(ax.refused(&[]).contains("is no Arduino library"));
    put(&ax.fx.project.join("libraries/Dial/Dial.h"), "x");
    symlink("/etc", ax.fx.project.join("libraries/Dial/etc")).expect("link");
    assert!(ax.refused(&[]).contains("is a link"));
}

#[test]
fn a_library_folder_that_is_itself_a_link_is_copied() {
    let ax = listing("ll-link", "[Dial]");
    put(&ax.at("work/Dial/Dial.h"), "x");
    fs::create_dir_all(ax.fx.project.join("libraries")).expect("make");
    symlink(ax.at("work/Dial"), ax.fx.project.join("libraries/Dial")).expect("link");
    ax.built();
    assert!(ax.out("libraries/Dial/Dial.h").is_file());
}

#[test]
fn libraries_need_the_framework_arduino() {
    let ax = listing("ll-idf", "[WiFi]");
    ax.yaml("framework: arduino", "framework: esp-idf");
    let e = ax.refused(&[]);
    assert!(e.contains("build only with Arduino"), "{e}");
}
