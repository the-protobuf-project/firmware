//! The tools of `fw build` for Arduino. A usual Arduino install needs only
//! arduino-cli and its data folder; the other four name the unpacked files of
//! the core of Espressif for a computer that has no such install.

use crate::specs::{Kind, Spec};

/// What the Arduino build looks for.
pub const ARDUINO_SPECS: &[Spec] = &[
    Spec {
        id: "arduino-cli",
        env: "TPP_ARDUINO_CLI",
        what: "arduino-cli 1.x, Arduino's own program that builds a sketch",
        kind: Kind::Exe,
        usual: &["PATH:arduino-cli"],
        optional: false,
    },
    Spec {
        id: "arduino-data",
        env: "TPP_ARDUINO_DATA",
        what: "Arduino's data folder, where the Arduino IDE and arduino-cli keep the installed cores (Arduino15 on a Mac, .arduino15 on Linux)",
        kind: Kind::Dir(&[]),
        usual: &["HOME:Library/Arduino15", "HOME:.arduino15"],
        optional: false,
    },
    Spec {
        id: "arduino-core",
        env: "TPP_ARDUINO_CORE",
        what: "the unpacked Arduino core for the ESP32 (arduino-esp32), used in place of the one in the data folder",
        kind: Kind::Dir(&["platform.txt", "boards.txt"]),
        usual: &[],
        optional: true,
    },
    Spec {
        id: "arduino-core-libs",
        env: "TPP_ARDUINO_CORE_LIBS",
        what: "the unpacked prebuilt ESP-IDF of that core for the ESP32-S3 (its tool esp32s3-libs)",
        kind: Kind::Dir(&["sdkconfig", "flags/cpp_flags"]),
        usual: &[],
        optional: true,
    },
    Spec {
        id: "arduino-compiler",
        env: "TPP_ARDUINO_COMPILER",
        what: "the folder of the Xtensa compiler of that core, the one that holds bin/ (its tool esp-x32)",
        kind: Kind::Dir(&["bin/xtensa-esp32s3-elf-g++"]),
        usual: &[],
        optional: true,
    },
    Spec {
        id: "arduino-esptool",
        env: "TPP_ARDUINO_ESPTOOL",
        what: "the folder that holds the program esptool for that core (its tool esptool_py)",
        kind: Kind::Dir(&["esptool"]),
        usual: &[],
        optional: true,
    },
    Spec {
        id: "arduino-options",
        env: "TPP_ARDUINO_OPTIONS",
        what: "board options of the core for your board, as KEY=VALUE with a comma between, such as FlashSize=8M",
        kind: Kind::Raw,
        usual: &[],
        optional: true,
    },
    Spec {
        id: "arduino-libraries",
        env: "TPP_ARDUINO_LIBRARIES",
        what: "a folder of Arduino libraries, one folder each, for the names under libraries: in firmware.yaml",
        kind: Kind::Dir(&[]),
        usual: &[],
        optional: true,
    },
];
