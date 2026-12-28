//! The tools of the gateway (`gateway: true` in firmware.yaml): two make its files, the third builds it.

use crate::specs::{Kind, Spec};

/// The ids that `fw generate` needs for a project with a gateway, besides its usual ones.
pub const GATEWAY_NEEDS: &[&str] = &["kiln", "protoc-gen-service"];

/// What the gateway needs from outside.
pub const GATEWAY_SPECS: &[Spec] = &[
    Spec {
        id: "kiln",
        env: "TPP_KILN",
        what: "the kiln compiler, which compiles the proto of the gateway and runs protoc-gen-service",
        kind: Kind::Exe,
        usual: &["PATH:kiln"],
        optional: false,
    },
    Spec {
        id: "protoc-gen-service",
        env: "TPP_PROTOC_GEN_SERVICE",
        what: "the plugin of the service repository, which writes the gRPC side of the gateway",
        kind: Kind::Exe,
        usual: &["@exe/protoc-gen-service", "PATH:protoc-gen-service"],
        optional: false,
    },
    Spec {
        id: "cargo",
        env: "TPP_CARGO",
        what: "cargo, the build tool of Rust, for fw build --gateway",
        kind: Kind::Exe,
        usual: &["PATH:cargo"],
        optional: false,
    },
];
