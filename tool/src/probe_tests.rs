//! Tests of the readers of vendor output and of the small file readers.

use crate::backup::stamp;
use crate::buildinfo::{json_field, parse_size, sdk_value, size_text};
use crate::esptool::{Verb, parse_major};
use crate::probe::{family, parse_probe, parse_security};

#[test]
fn chip_families_are_read_from_descriptions() {
    assert_eq!(family("ESP32-S3 (QFN56) (revision v0.2)"), "esp32s3");
    assert_eq!(family("ESP32-S3-PICO-1 (LGA56) (revision v0.2)"), "esp32s3");
    assert_eq!(family("ESP32-D0WD-V3 (revision v3.0)"), "esp32");
    assert_eq!(family("ESP32-C6 (revision v0.1)"), "esp32c6");
    assert_eq!(family("ESP32-S3 in Secure Download Mode"), "esp32s3");
}

#[test]
fn both_esptool_generations_are_read() {
    let four = "Chip is ESP32-S3 (QFN56) (revision v0.1)\nMAC: 7C:DF:A1:00:11:22\nDetected flash size: 8MB\n";
    let five = "Chip type:          ESP32-S3 (QFN56) (revision v0.2)\nMAC:                7c:df:a1:00:11:22\nDetected flash size: 16MB\n";
    let (a, b) = (
        parse_probe("p", four).expect("4.x"),
        parse_probe("p", five).expect("5.x"),
    );
    assert_eq!(
        (a.chip.as_str(), a.flash_size, a.mac.as_deref()),
        ("esp32s3", Some(8 << 20), Some("7cdfa1001122"))
    );
    assert_eq!(
        (b.chip.as_str(), b.flash_size, b.chip_text.as_str()),
        (
            "esp32s3",
            Some(16 << 20),
            "ESP32-S3 (QFN56) (revision v0.2)"
        )
    );
    let sdm = parse_probe("p", "Chip is ESP32-S3 in Secure Download Mode\n").expect("sdm");
    assert!(sdm.secure_download && sdm.flash_size.is_none());
    assert!(parse_probe("p", "garbage\n").is_err());
}

#[test]
fn security_needs_both_lines() {
    let on = parse_security("Secure Boot: Enabled\nFlash Encryption: Disabled\n").expect("read");
    assert!(on.secure_boot && !on.flash_encryption);
    assert!(parse_security("Secure Boot: Disabled\n").is_err());
    assert!(parse_security("").is_err());
}

#[test]
fn versions_are_read_from_either_banner_and_the_commands_follow() {
    assert_eq!(parse_major("esptool.py v4.11.0\n4.11.0\n"), Some(4));
    assert_eq!(parse_major("esptool v5.7.0\n5.7.0\n"), Some(5));
    assert_eq!(parse_major("no version here"), None);
    assert_eq!(Verb::FlashId.spell(4), "flash_id");
    assert_eq!(Verb::FlashId.spell(5), "flash-id");
    assert_eq!(Verb::GetSecurityInfo.spell(5), "get-security-info");
    assert_eq!(Verb::ReadFlash.spell(4), "read_flash");
    assert_eq!(Verb::ReadMac.spell(5), "read-mac");
}

#[test]
fn file_readers() {
    assert_eq!(
        json_field("{\n  \"a\": \"x y\",\n  \"n\": 12\n}", "a").as_deref(),
        Some("x y")
    );
    assert_eq!(
        json_field("{\"project_name\":\"blink\"}", "project_name").as_deref(),
        Some("blink")
    );
    assert_eq!(json_field("{}", "a"), None);
    assert_eq!(
        sdk_value("A=1\nCONFIG_X=\"2MB\"\n", "CONFIG_X").as_deref(),
        Some("2MB")
    );
    assert_eq!(
        sdk_value("CONFIG_XY=\"2MB\"\n", "CONFIG_X"),
        None,
        "a longer name is not the name"
    );
    assert_eq!(
        (parse_size("8MB"), parse_size("256KB"), parse_size("x")),
        (Some(8 << 20), Some(256 << 10), None)
    );
    assert_eq!(
        (size_text(8 << 20), size_text(0)),
        ("8MB".to_owned(), "none".to_owned())
    );
}

#[test]
fn the_backup_stamp_is_utc() {
    assert_eq!(stamp(0), "19700101-000000");
    assert_eq!(stamp(1_000_000_000), "20010909-014640");
    assert_eq!(stamp(1_798_329_600 + 3661), "20261227-010101");
}
