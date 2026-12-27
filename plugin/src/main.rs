//! protoc-gen-firmware is a kiln plugin. It is an ordinary protoc plugin, so
//! kiln, protoc and buf all run it:
//!
//! ```text
//! kiln --emit=firmware=gen
//! protoc --firmware_out=gen api.proto
//! ```
//!
//! The code is in the library (lib.rs), which the tool `fw` shares.

use protoc_gen_firmware::{generate, options, setup};

fn main() {
    setup();
    options().run(generate::generate);
}
