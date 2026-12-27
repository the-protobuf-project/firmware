//! protoc-gen-firmware is a kiln plugin. It is an ordinary protoc plugin, so
//! kiln, protoc and buf all run it:
//!
//! ```text
//! kiln --emit=firmware=gen
//! protoc --firmware_out=gen api.proto
//! ```
//!
//! Under kiln the API graph and the facts come with the request. Under protoc
//! and buf the plugin runs kiln to get them, so kiln must be installed.

mod check;
#[cfg(test)]
mod check_tests;
mod error;
mod error_text;
mod generate;
#[cfg(test)]
mod generate_tests;
mod keys;
mod model;
#[cfg(test)]
mod model_tests;
mod read;
mod read_cx;
mod read_part;
#[cfg(test)]
mod tests;
mod yaml;
mod yaml_lex;
mod yaml_list;
mod yaml_scalar;
#[cfg(test)]
mod yaml_tests;

use kiln_abi::header;
use kiln_abi::plugin::Options;

/// The plugin's version, written in the header of each file.
const VERSION: &str = "v0.1.0";

/// The editions the plugin supports. The default is proto2 to edition 2024.
fn options() -> Options {
    Options::default()
}

/// Sets up the header of the generated files. The tests call it too, where
/// the program is the test binary, so the header names the plugin.
fn setup() {
    header::set_tool("protoc-gen-firmware");
    header::set_project("github.com/the-protobuf-project/firmware");
}

fn main() {
    setup();
    options().run(generate::generate);
}
