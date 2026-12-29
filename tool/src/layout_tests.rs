//! Tests of the build files: every word is filled in, every key of config/ reaches both builds, and a file of the owner is never overwritten.

use crate::layout::Layout;
use crate::template::{MARK, build_files};
use crate::testutil::{put, temp};
use protoc_gen_firmware::config;
use protoc_gen_firmware::config_topics::{TOPICS, variable};
use protoc_gen_firmware::model::Wiring;
use protoc_gen_firmware::read::read_with;
use std::collections::BTreeMap;
use std::fs;

/// A project of the template, as the reader gives it, with these lines at the end of firmware.yaml.
fn wiring(language: &str, more: &str) -> Wiring {
    let yaml = include_str!("../template/project/firmware.yaml")
        .replace("@NAME@", "lamp")
        .replace("@BOARD@", "esp32s3")
        .replace("@FRAMEWORK@", "esp-idf")
        .replace("@GATEWAY@", "# gateway: true")
        .replace("@LANGUAGE@", language);
    let ini = |name: &str, text: &str| (name.to_owned(), text.replace("@TITLE@", "Lamp"));
    let files: BTreeMap<_, _> = [
        ini(
            "usb.ini",
            include_str!("../template/project/config/usb.ini"),
        ),
        ini(
            "bluetooth.ini",
            include_str!("../template/project/config/bluetooth.ini"),
        ),
        ini(
            "encryption.ini",
            include_str!("../template/project/config/encryption.ini"),
        ),
        ini(
            "device.ini",
            include_str!("../template/project/config/device.ini"),
        ),
    ]
    .into();
    let c = config::read("config/", &files).expect("the ini files of the template are good");
    read_with("firmware.yaml", &(yaml + more), Some(c))
        .expect("firmware.yaml of the template is good")
}

/// The text of one file.
fn text(files: &[(String, String)], path: &str) -> String {
    let found = files.iter().find(|(p, _)| p == path);
    found.unwrap_or_else(|| panic!("no {path}")).1.clone()
}

#[test]
fn every_word_is_filled_in_and_every_file_has_the_mark() {
    for w in [
        wiring("cpp", ""),
        wiring("c", ""),
        wiring("cpp", "device_service: true\n"),
    ] {
        for (path, t) in build_files(&w) {
            assert!(t.contains(MARK), "{path}");
            for word in t.split('@').skip(1) {
                let left = !word.is_empty()
                    && !word.starts_with("TPP_CFG_")
                    && word.bytes().all(|b| b.is_ascii_uppercase() || b == b'_');
                assert!(!left, "{path}: @{word}@ is left");
            }
            assert!(!t.contains("firmware.yaml:"), "{path}");
        }
    }
}

#[test]
fn both_builds_get_every_key_of_config() {
    let files = build_files(&wiring("cpp", ""));
    let (pio, cmake) = (
        text(&files, "platformio.ini"),
        text(&files, "gen/build/firmware.cmake"),
    );
    for t in TOPICS {
        for k in t.keys {
            let v = variable(t.name, k.name);
            assert!(
                pio.contains(&format!("\"-D{v}=${{{}.{}}}\"", t.name, k.name)),
                "{v}"
            );
            assert!(cmake.contains(&format!("tpp_check({v} ")), "{v}");
        }
    }
    assert!(pio.contains("[encryption]\nenabled = absent\nkey_id = absent\n"));
    assert!(cmake.contains("tpp_absent(TPP_CFG_ENCRYPTION_ENABLED config/encryption.ini"));
    assert!(
        !pio.contains("-DTPP_CFG_DEVICE_NAME=Lamp"),
        "a value of config/ is not in a generated file"
    );
}

#[test]
fn the_c_app_and_the_device_service_are_built_only_when_they_are_there() {
    let messages = "gen/build/lamp_messages/CMakeLists.txt";
    let (cpp, c) = (
        build_files(&wiring("cpp", "")),
        build_files(&wiring("c", "")),
    );
    assert!(text(&c, messages).contains("app/app.c") && !text(&cpp, messages).contains("app.c"));
    assert!(text(&c, "host/CMakeLists.txt").contains("app/app.c"));
    let device = build_files(&wiring("cpp", "device_service: true\n"));
    for path in ["src/CMakeLists.txt", "host/CMakeLists.txt"] {
        assert!(
            text(&device, path).contains("device") && !text(&cpp, path).contains("device_service"),
            "{path}"
        );
    }
}

#[test]
fn a_file_of_the_owner_is_refused_and_stays() {
    let t = temp("layout");
    let (project, stage, nanopb) = (t.0.join("p"), t.0.join("s"), t.0.join("n"));
    for f in [
        "LICENSE.txt",
        "pb.h",
        "pb_common.c",
        "pb_common.h",
        "pb_decode.c",
        "pb_decode.h",
        "pb_encode.c",
        "pb_encode.h",
    ] {
        put(&nanopb.join(f), "x");
    }
    let layout = Layout::stage(&wiring("cpp", ""), &stage, &nanopb)
        .expect("staged")
        .expect("has config/");
    assert!(
        stage.join("gen/build/nanopb/pb.h").is_file() && !stage.join("platformio.ini").exists()
    );
    put(&project.join("CMakeLists.txt"), "mine");
    let e = layout.refuse(&project).expect_err("refused");
    assert!(e.contains("`CMakeLists.txt` is not from fw"), "{e}");
    fs::remove_file(project.join("CMakeLists.txt")).expect("removed");
    layout.refuse(&project).expect("nothing in the way");
    assert_eq!(layout.stale(&project).len(), 4);
    assert_eq!(layout.write(&project), Ok(4));
    assert!(layout.stale(&project).is_empty());
    let pio = project.join("platformio.ini");
    put(
        &pio,
        &(fs::read_to_string(&pio).expect("read") + "; more\n"),
    );
    assert_eq!(layout.stale(&project), ["platformio.ini: differs"]);
    layout
        .refuse(&project)
        .expect("it has the mark, so fw may write it again");
}
