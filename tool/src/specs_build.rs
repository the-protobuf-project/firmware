//! The tools of `fw build`, `fw flash` and `fw watch`. The variable names are
//! those of Link's build.sh for the ESP32-S3, so one shell setup serves both.

use crate::specs::{Kind, Spec};

/// What the build and flash commands look for.
pub const BUILD_SPECS: &[Spec] = &[
    Spec {
        id: "idf-path",
        env: "TPP_IDF_PATH",
        what: "the ESP-IDF folder (version 6; it holds tools/cmake/project.cmake)",
        kind: Kind::Dir(&["tools/cmake/project.cmake"]),
        usual: &[],
        optional: false,
    },
    Spec {
        id: "xtensa-bin",
        env: "TPP_XTENSA_BIN",
        what: "the folder of the Xtensa compiler (xtensa-esp32s3-elf-gcc and its size tool)",
        kind: Kind::Dir(&["xtensa-esp32s3-elf-gcc", "xtensa-esp32s3-elf-size"]),
        usual: &[],
        optional: false,
    },
    Spec {
        id: "idf-python",
        env: "TPP_IDF_PYTHON",
        what: "the Python of ESP-IDF's own environment (it has kconfgen and the rest)",
        kind: Kind::Exe,
        usual: &[],
        optional: false,
    },
    Spec {
        id: "cmake",
        env: "TPP_CMAKE",
        what: "cmake, which configures and runs every build",
        kind: Kind::Exe,
        usual: &["PATH:cmake"],
        optional: false,
    },
    Spec {
        id: "ninja",
        env: "TPP_NINJA",
        what: "ninja, which ESP-IDF's cmake build runs",
        kind: Kind::Exe,
        usual: &["PATH:ninja"],
        optional: false,
    },
    Spec {
        id: "esptool",
        env: "TPP_ESPTOOL",
        what: "esptool, the vendor program that reads and checks the board (else the IDF Python runs it as a module)",
        kind: Kind::Exe,
        usual: &["PATH:esptool", "PATH:esptool.py"],
        optional: true,
    },
    Spec {
        id: "esptool-dir",
        env: "TPP_ESPTOOL_DIR",
        what: "folders put on PYTHONPATH so that `python -m esptool` works (separated by colons)",
        kind: Kind::Raw,
        usual: &[],
        optional: true,
    },
    Spec {
        id: "esp-rom-elfs",
        env: "TPP_ESP_ROM_ELFS",
        what: "a folder of ROM ELF files for ESP-IDF (it silences a warning)",
        kind: Kind::Dir(&[]),
        usual: &[],
        optional: true,
    },
];
