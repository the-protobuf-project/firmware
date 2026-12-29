//! The library of protoc-gen-firmware: the strict firmware.yaml reader, the
//! wiring model and its checks, and the wiring table. The plugin (main.rs)
//! and the command-line tool `fw` share it, so the tool reads firmware.yaml
//! and prints findings with exactly the plugin's code and messages.
//!
//! Under kiln the API graph and the facts come with the request. Under protoc
//! and buf the plugin runs kiln to get them, so kiln must be installed.

mod arduino_names;
#[cfg(test)]
mod arduino_names_tests;
pub mod bluetooth;
#[cfg(test)]
mod bluetooth_tests;
pub mod check;
mod check_pins;
#[cfg(test)]
mod check_real_tests;
#[cfg(test)]
mod check_tests;
pub mod claim;
#[cfg(test)]
mod claim_tests;
pub mod config;
mod config_check;
#[cfg(test)]
mod config_encryption_tests;
#[cfg(test)]
mod config_tests;
pub mod config_topics;
pub mod emit;
pub mod emit_c;
pub mod emit_c_parts;
#[cfg(test)]
mod emit_c_parts_tests;
pub mod emit_c_remembered;
pub mod emit_c_settings;
#[cfg(test)]
mod emit_c_settings_tests;
#[cfg(test)]
mod emit_c_tests;
pub mod emit_ctl;
#[cfg(test)]
mod emit_ctl_tests;
pub mod emit_device;
#[cfg(test)]
mod emit_device_tests;
pub mod emit_entry;
#[cfg(test)]
mod emit_entry_tests;
pub mod emit_gateway;
#[cfg(test)]
mod emit_gateway_tests;
pub mod emit_model;
pub mod emit_parts;
pub mod emit_remembered;
pub mod emit_run;
pub mod emit_settings;
pub mod emit_sketch;
#[cfg(test)]
mod emit_sketch_tests;
pub mod emit_switch;
#[cfg(test)]
mod emit_switch_tests;
#[cfg(test)]
mod emit_tests;
pub mod encryption;
#[cfg(test)]
mod encryption_tests;
pub mod error;
pub mod error_text;
#[cfg(test)]
mod find_block_tests;
#[cfg(test)]
mod find_build_tests;
pub mod find_out;
pub mod find_plan;
#[cfg(test)]
mod find_tests;
pub mod framework;
#[cfg(test)]
mod framework_tests;
pub mod generate;
#[cfg(test)]
mod generate_tests;
pub mod ini;
pub mod keys;
mod limits;
#[cfg(test)]
mod limits_tests;
mod lock_check;
#[cfg(test)]
mod lock_check_tests;
pub mod model;
#[cfg(test)]
mod model_tests;
pub mod names;
#[cfg(test)]
mod names_tests;
mod names_words;
#[cfg(test)]
mod parts_limit_tests;
#[cfg(test)]
mod parts_tests;
pub mod pin_table;
pub mod read;
mod read_build;
mod read_cx;
mod read_find;
mod read_part;
pub mod remembered;
mod remembered_shape;
#[cfg(test)]
mod remembered_tests;
pub mod settings;
#[cfg(test)]
mod settings_check_tests;
mod settings_range;
#[cfg(test)]
mod settings_refuse_tests;
mod settings_rules;
mod settings_service;
#[cfg(test)]
mod settings_service_tests;
#[cfg(test)]
mod settings_tests;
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
pub fn options() -> Options {
    Options::default()
}

/// Sets up the header of the generated files. The tests call it too, where
/// the program is the test binary, so the header names the plugin.
pub fn setup() {
    header::set_tool("protoc-gen-firmware");
    header::set_project("github.com/the-protobuf-project/firmware");
}
