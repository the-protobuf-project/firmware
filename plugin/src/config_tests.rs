//! Tests of config/: the good files, every kind of mistake with its file and line, and what firmware.yaml may no longer say.

use crate::config::{Config, read};
use crate::config_topics::{TOPICS, variable};
use crate::read::read_with;
use std::collections::BTreeMap;

/// A good device.ini.
const DEVICE: &str = "; the device\n[device]\nname = My lamp ; in the air\nversion = 0.1.0\nconsole = uart0\nmain_stack = 8192\noptimize = size\nflash = 8MB\n";

/// The three files, with these texts for usb.ini and bluetooth.ini.
fn files(usb: &str, bluetooth: &str, device: &str) -> BTreeMap<String, String> {
    [
        ("usb.ini", usb),
        ("bluetooth.ini", bluetooth),
        ("device.ini", device),
    ]
    .map(|(n, t)| (n.to_owned(), t.to_owned()))
    .into()
}

/// The good files with this word for enabled.
fn good(enabled: &str) -> BTreeMap<String, String> {
    let bluetooth = format!("[bluetooth]\nenabled = {enabled}\nstart_with = usb\n");
    files("[usb]\nport = usb\n", &bluetooth, DEVICE)
}

/// The configuration of good files.
fn config(enabled: &str) -> Config {
    read("config/", &good(enabled)).expect("good files")
}

/// The message for files that are refused.
fn refused(f: &BTreeMap<String, String>) -> String {
    read("config/", f).expect_err("must be refused").to_string()
}

#[test]
fn reads_every_key_and_hands_it_to_the_build() {
    let c = config("switchable");
    assert_eq!(c.get("device", "name"), "My lamp");
    let d = c.defines();
    assert_eq!(d.len(), TOPICS.iter().map(|t| t.keys.len()).sum::<usize>());
    assert!(d.contains(&"-DTPP_CFG_DEVICE_NAME=My lamp".to_owned()));
    assert!(d.contains(&"-DTPP_CFG_BLUETOOTH_ENABLED=switchable".to_owned()));
    assert_eq!(variable("usb", "port"), "TPP_CFG_USB_PORT");
}

#[test]
fn names_the_file_and_the_line_of_a_mistake() {
    let bt = "[bluetooth]\nenabled = no\nstart_with = usb\n";
    let usb = "[usb]\nport = usb\n";
    for (f, start) in [
        (
            files("[usb]\n# which\nport = usb1\n", bt, DEVICE),
            "config/usb.ini:3: [usb] port must be one of usb, uart0, not `usb1`.",
        ),
        (
            files("[usb]\nprot = usb\n", bt, DEVICE),
            "config/usb.ini:2: unknown key [usb] prot. The nearest known key is `port`.",
        ),
        (
            files(usb, "[bluetooth]\nenabled = no\n", DEVICE),
            "config/bluetooth.ini:1: [bluetooth] start_with is not set.",
        ),
        (
            files(usb, "[bluetoth]\n", DEVICE),
            "config/bluetooth.ini:1: unknown key [bluetoth]. The nearest known key is `[bluetooth]`.",
        ),
        (
            files("port = usb\n", bt, DEVICE),
            "config/usb.ini:1: a key comes after a section.",
        ),
        (
            files("[usb]\nport = usb\nport = uart0\n", bt, DEVICE),
            "config/usb.ini:3: this key is in the section twice.",
        ),
        (
            files("[usb]\nport =\n  usb\n", bt, DEVICE),
            "config/usb.ini:3: a line of an ini file starts at its left edge",
        ),
        (
            files("[usb]\nport\n", bt, DEVICE),
            "config/usb.ini:2: this is no `key = value`",
        ),
        (
            files("", bt, DEVICE),
            "config/usb.ini:1: the section [usb] is missing.",
        ),
        (
            files(usb, bt, &DEVICE.replace("8192", "100")),
            "config/device.ini:6: [device] main_stack must be a whole number from 4096 to 65536, not `100`.",
        ),
        (
            files(usb, bt, &DEVICE.replace("My lamp", "My \"lamp\"")),
            "config/device.ini:3: [device] name must be 1 to 29 letters",
        ),
    ] {
        let e = refused(&f);
        assert!(e.starts_with(start), "{e}\nnot\n{start}");
    }
}

#[test]
fn refuses_a_console_on_the_wire_of_link_unless_the_wire_is_not_used() {
    let on = |enabled: &str| {
        let mut f = good(enabled);
        f.insert("device.ini".into(), DEVICE.replace("uart0", "usb"));
        f
    };
    for enabled in ["no", "switchable"] {
        let e = refused(&on(enabled));
        assert!(
            e.starts_with(
                "config/device.ini:5: [device] console must be another place than Link's"
            ) && e.contains("config/usb.ini:2 says port = usb"),
            "{e}"
        );
    }
    assert!(read("config/", &on("yes")).is_ok());
}

#[test]
fn refuses_a_missing_file_an_unknown_one_and_a_local_one_that_configures() {
    let mut f = good("no");
    f.remove("usb.ini");
    assert!(refused(&f).starts_with("config/usb.ini:1: the file is missing."));
    let mut f = good("no");
    f.insert("encryption.ini".into(), "[encryption]\n".into());
    assert!(refused(&f).starts_with("config/encryption.ini:1: fw knows no such file."));
    let mut f = good("no");
    f.insert(
        "local.ini".into(),
        "[env:esp32s3]\nlib_deps =\n  symlink://x\n".into(),
    );
    assert!(read("config/", &f).is_ok(), "PlatformIO's own syntax");
    f.insert(
        "local.ini".into(),
        "[env:esp32s3]\nlib_deps = symlink://x\n[bluetooth]\nenabled = yes\n".into(),
    );
    assert!(
        refused(&f).starts_with("config/local.ini:3: a section of local.ini must be [env:...]")
    );
}

#[test]
fn firmware_yaml_no_longer_says_what_config_says() {
    let yaml = |build: &str, more: &str| {
        format!(
            "firmware: v1\nname: lamp\nproto: proto/lamp/v1/lamp.proto\nbuild:\n{build}wiring:\n  led:\n    part: led\n    kind: ws2812\n    pin: 48\n    safe: \"off\"\n{more}"
        )
    };
    let base = "  board: esp32s3\n  framework: esp-idf\n";
    let with = |text: &str| read_with("firmware.yaml", text, Some(config("no")));
    let w = with(&yaml(base, "")).expect("no transports are needed");
    assert!(w.build.transports.is_empty());
    for (text, start) in [
        (
            yaml(&format!("{base}  transports: [usb]\n"), ""),
            "firmware.yaml:7: build.transports must be left out",
        ),
        (
            yaml(base, "find:\n  name: Lamp\n"),
            "firmware.yaml:14: find must be left out",
        ),
        (
            yaml("  board: esp32s3\n  framework: host\n", ""),
            "firmware.yaml:6: build.framework must be esp-idf",
        ),
    ] {
        let e = with(&text).expect_err("refused").to_string();
        assert!(e.starts_with(start), "{e}");
        assert!(
            !e.contains("config/usb.ini:"),
            "the place is in firmware.yaml: {e}"
        );
    }
    let e = read_with("firmware.yaml", &yaml(base, ""), None).expect_err("without config/");
    assert!(e.to_string().contains("build.transports is not set"), "{e}");
}
