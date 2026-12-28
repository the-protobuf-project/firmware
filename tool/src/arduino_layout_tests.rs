//! Tests of the sketchbook: what goes where, what is written again, what is
//! removed, and that nothing outside the build folder is touched.

use crate::fakes_arduino::{Ax, MANIFEST};
use crate::testutil::put;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

/// The text of a file.
fn text(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// Writes the manifest of the fake runtime-cpp with a line more at the start of a library.
fn manifest(ax: &Ax, more: &str) {
    let m = MANIFEST.replacen(
        "library tpp_link\n",
        &format!("library tpp_link\n{more}\n"),
        1,
    );
    put(
        &ax.at("rt/firmware/boards/esp32s3/arduino/libraries.txt"),
        &m,
    );
}

#[test]
fn the_sketchbook_has_the_sketch_and_the_libraries() {
    let ax = Ax::new("al-all");
    ax.built();
    let app = text(&ax.fx.project.join("app/app.hpp"));
    assert_eq!(
        text(&ax.out("blink/app.hpp")),
        app,
        "the owner's file as it is"
    );
    assert_eq!(
        text(&ax.out("blink/build_opt.h")),
        "-DA=1\n-DB=\\\"x.h\\\"\n-DTPP_FW_LOOP_STACK=9000\n"
    );
    for f in [
        "blink/blink.ino",
        "blink/blink.wiring.hpp",
        "libraries/tpp_link/src/tpp/link.h",
        "libraries/tpp_link/src/tpp/a.c",
        "libraries/tpp_link/src/tpp/b.c",
        "libraries/tpp_link/src/tpp_link.h",
        "libraries/nanopb/src/pb.h",
        "libraries/nanopb/src/nanopb.h",
        "libraries/blink_messages/src/blink/v1/blink.pb.c",
        "libraries/blink_messages/src/blink/v1/Blink.service.hpp",
        "libraries/blink_messages/src/blink_messages.h",
    ] {
        assert!(ax.out(f).is_file(), "{f}");
    }
    // Not the program of the computer, not the device library without the service, not a file that no line names.
    for f in [
        "blink/blink.main.cpp",
        "libraries/tpp_device",
        "libraries/tpp_link/src/tpp/notes.txt",
    ] {
        assert!(!ax.out(f).exists(), "{f}");
    }
    assert_eq!(
        text(&ax.out("libraries/tpp_firmware/src/tpp_firmware.h")),
        "// ours\n"
    );
    let p = text(&ax.out("libraries/nanopb/library.properties"));
    assert!(
        p.starts_with("name=nanopb\nversion=") && p.contains("architectures=esp32\n"),
        "{p}"
    );
}

#[test]
fn the_device_library_is_there_with_the_service_only() {
    let ax = Ax::new("al-device");
    ax.yaml("name: blink\n", "name: blink\ndevice_service: true\n");
    ax.built();
    assert!(ax.out("libraries/tpp_device/src/device.cpp").is_file());
    assert!(ax.out("libraries/tpp_device/src/tpp_device.h").is_file());
}

#[test]
fn only_changed_files_are_written_and_stale_ones_go() {
    let ax = Ax::new("al-stale");
    ax.built();
    let again = ax.built();
    assert!(again.contains("(0 files written, 0 removed)"), "{again}");
    put(&ax.fx.project.join("app/more.hpp"), "x");
    put(&ax.out("blink/old.hpp"), "x");
    put(&ax.out("libraries/Old/src/Old.h"), "x");
    let third = ax.built();
    assert!(third.contains("(1 files written, 2 removed)"), "{third}");
    assert!(!ax.out("libraries/Old").exists() && !ax.out("blink/old.hpp").exists());
    fs::remove_file(ax.fx.project.join("app/more.hpp")).expect("remove");
    ax.built();
    assert!(!ax.out("blink/more.hpp").exists());
}

#[test]
fn a_renamed_project_leaves_no_old_sketch() {
    let ax = Ax::new("al-rename");
    ax.built();
    put(&ax.out("notes.txt"), "mine");
    ax.yaml("name: blink", "name: blonk");
    put(
        &ax.fx.project.join("gen/firmware/blonk.ino"),
        "// the entry\n",
    );
    ax.built();
    assert!(ax.out("blonk/blonk.ino").is_file());
    assert!(!ax.out("blink").exists() && !ax.out("libraries/blink_messages").exists());
    assert_eq!(
        text(&ax.out("notes.txt")),
        "mine",
        "fw removes only what it lays out"
    );
}

#[test]
fn links_in_the_build_folder_are_removed_and_never_followed() {
    let ax = Ax::new("al-links");
    ax.built();
    put(&ax.at("mine/keep.txt"), "keep");
    fs::remove_dir_all(ax.out("libraries")).expect("remove");
    symlink(ax.at("mine"), ax.out("libraries")).expect("link");
    fs::remove_file(ax.out("blink/app.hpp")).expect("remove");
    symlink(ax.at("mine/keep.txt"), ax.out("blink/app.hpp")).expect("link");
    ax.built();
    assert_eq!(text(&ax.at("mine/keep.txt")), "keep");
    assert_eq!(fs::read_dir(ax.at("mine")).expect("read").count(), 1);
    assert!(!ax.out("libraries").is_symlink() && !ax.out("blink/app.hpp").is_symlink());
    // What arduino-cli and fw write beside them, and the build folder itself: a link is refused.
    fs::remove_file(ax.out("fw-build.json")).expect("remove");
    symlink(ax.at("mine/keep.txt"), ax.out("fw-build.json")).expect("link");
    assert!(ax.refused(&[]).contains("fw-build.json` is a link"));
    fs::remove_file(ax.out("fw-build.json")).expect("remove");
    fs::rename(ax.out(""), ax.at("elsewhere")).expect("move");
    symlink(
        ax.at("elsewhere"),
        ax.fx.project.join("build/esp32s3-arduino"),
    )
    .expect("link");
    assert!(ax.refused(&[]).contains("is a link"));
}

#[test]
fn manifest_lines_that_do_not_fit_the_files_are_refused() {
    for (line, want) in [
        ("copy link/none.c x.c", "there is no such file"),
        ("copy link/none/*.c x/", "none/*.c`"),
        ("copy link/src/*.cpp x/", "there is no such file"),
        ("copy link/link.h tpp/a.c", "two copies go to `tpp/a.c`"),
        ("copy link/link.h TPP/A.C", "two copies go to"),
        ("copy link/out.c x.c", "is a link out of its folder"),
    ] {
        let ax = Ax::new("al-bad");
        put(&ax.at("secret.c"), "x");
        symlink(ax.at("secret.c"), ax.at("rt/link/out.c")).expect("link");
        manifest(&ax, line);
        let e = ax.refused(&[]);
        assert!(
            e.contains("libraries.txt:") && e.contains(want),
            "{line}: {e}"
        );
        assert!(
            !ax.out("").exists(),
            "nothing is written before the plan is whole"
        );
    }
}

#[test]
fn files_of_app_that_arduino_would_miss_or_mix_up_are_refused() {
    for (file, want) in [
        ("app/other.ino", "is a sketch"),
        ("app/parts/x.cpp", "would not be compiled"),
        ("app/build_opt.h", "two files would be"),
        ("app/blink.wiring.hpp", "two files would be"),
    ] {
        let ax = Ax::new("al-app");
        put(&ax.fx.project.join(file), "x");
        let e = ax.refused(&[]);
        assert!(e.contains(want), "{file}: {e}");
    }
    let ax = Ax::new("al-app-ok");
    put(&ax.fx.project.join("app/src/x.cpp"), "x");
    put(&ax.fx.project.join("app/parts/x.hpp"), "x");
    put(&ax.fx.project.join("app/.DS_Store"), "x");
    ax.built();
    assert!(ax.out("blink/src/x.cpp").is_file() && !ax.out("blink/.DS_Store").exists());
    symlink("/etc", ax.fx.project.join("app/etc")).expect("link");
    assert!(ax.refused(&[]).contains("is a link"));
}
