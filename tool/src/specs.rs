//! The table of what fw needs from outside: each tool or folder, the flag and
//! the environment variable that name it, and the usual places to look.
//! The variable names are those of the old shell script, so a shell set up for it works.

use crate::specs_arduino::ARDUINO_SPECS;
use crate::specs_build::BUILD_SPECS;
use crate::specs_gateway::GATEWAY_SPECS;

/// How to tell that a path is the thing wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A file that can be run.
    Exe,
    /// A folder that holds every one of these files, given relative to it.
    Dir(&'static [&'static str]),
    /// Any text, kept as written (a list of folders for PYTHONPATH, say).
    Raw,
}

/// One thing fw must find.
#[derive(Debug)]
pub struct Spec {
    /// The name, which is also the flag (`--NAME`).
    pub id: &'static str,
    /// The environment variable that names it.
    pub env: &'static str,
    /// What it is for, in plain words, for the message when it is missing.
    pub what: &'static str,
    /// How a good one looks.
    pub kind: Kind,
    /// The usual places, tried in order. `@project/`, `@exe/`, `@up/` (each
    /// folder above the project) and `@nanopb/` (beside the nanopb folder)
    /// start a path; `HOME:` a path in the home folder; `PATH:name` searches the PATH for a program.
    pub usual: &'static [&'static str],
    /// True when fw can go on without it.
    pub optional: bool,
}

/// Everything fw looks for.
pub const SPECS: &[Spec] = &[
    Spec {
        id: "protoc",
        env: "TPP_PROTOC",
        what: "the protocol buffers compiler that fw drives",
        kind: Kind::Exe,
        usual: &["PATH:protoc"],
        optional: false,
    },
    Spec {
        id: "protoc-gen-link",
        env: "TPP_PROTOC_GEN_LINK",
        what: "Link's protoc plugin (tables, services, contract, nanopb options)",
        kind: Kind::Exe,
        usual: &[
            "@exe/protoc-gen-link",
            "PATH:protoc-gen-link",
            "@up/link/plugin/target/release/protoc-gen-link",
        ],
        optional: false,
    },
    Spec {
        id: "protoc-gen-firmware",
        env: "TPP_PROTOC_GEN_FIRMWARE",
        what: "the firmware plugin (the wiring table)",
        kind: Kind::Exe,
        usual: &[
            "@exe/protoc-gen-firmware",
            "PATH:protoc-gen-firmware",
            "@up/firmware/plugin/target/release/protoc-gen-firmware",
            "@up/plugin/target/release/protoc-gen-firmware",
        ],
        optional: false,
    },
    Spec {
        id: "nanopb-dir",
        env: "TPP_NANOPB_DIR",
        what: "a nanopb checkout (its generator/ folder holds nanopb_generator.py)",
        kind: Kind::Dir(&["generator/nanopb_generator.py"]),
        usual: &["@project/.toolchains/nanopb", "@up/.toolchains/nanopb"],
        optional: false,
    },
    Spec {
        id: "python",
        env: "TPP_PYTHON",
        what: "a Python that has the protobuf module, to run nanopb's generator",
        kind: Kind::Exe,
        usual: &["@nanopb/nanopb-venv/bin/python", "PATH:python3"],
        optional: false,
    },
    Spec {
        id: "inc-google",
        env: "TPP_INC_GOOGLE",
        what: "a folder that holds google/api/ and google/rpc/ (protos)",
        kind: Kind::Dir(&["google/api/annotations.proto", "google/rpc/code.proto"]),
        usual: &[
            "@project/third_party",
            "@up/third_party",
            "@up/link/plugin/tests/common",
        ],
        optional: false,
    },
    Spec {
        id: "inc-buf",
        env: "TPP_INC_BUF",
        what: "a folder that holds buf/validate/validate.proto",
        kind: Kind::Dir(&["buf/validate/validate.proto"]),
        usual: &[
            "@project/third_party",
            "@up/third_party",
            "@up/link/plugin/tests/common",
        ],
        optional: false,
    },
    Spec {
        id: "fw-proto",
        env: "TPP_FW_PROTO",
        what: "the standard protos: the proto/ folder of the firmware repository",
        kind: Kind::Dir(&["tpp/firmware/v1/device.proto"]),
        usual: &[
            "@project/../../proto",
            "@up/firmware/proto",
            "@exe/../../proto",
        ],
        optional: false,
    },
    Spec {
        id: "runtime",
        env: "TPP_RUNTIME",
        what: "the runtime-cpp checkout, to check that the board has a folder",
        kind: Kind::Dir(&[]),
        usual: &[],
        optional: true,
    },
];

/// Every spec: those of generation, those of build and flash, those of Arduino, and those of the gateway.
pub fn all() -> impl Iterator<Item = &'static Spec> {
    SPECS
        .iter()
        .chain(BUILD_SPECS.iter())
        .chain(ARDUINO_SPECS.iter())
        .chain(GATEWAY_SPECS.iter())
}

/// Returns the spec with this id, if there is one.
pub fn spec(id: &str) -> Option<&'static Spec> {
    all().find(|s| s.id == id)
}
