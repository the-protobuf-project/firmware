//! fw: the one command that runs all generation of a firmware project, so
//! that nobody writes a generate.sh. `fw generate` makes gen/ and checks
//! link.lock; `fw check` reads firmware.yaml and prints every finding.
//! It drives protoc and the plugins; see README.md.

mod arduino_call;
mod arduino_core;
mod arduino_image;
mod arduino_layout;
#[cfg(test)]
mod arduino_layout_tests;
mod arduino_libs;
#[cfg(test)]
mod arduino_libs_tests;
mod arduino_lines;
mod arduino_manifest;
#[cfg(test)]
mod arduino_manifest_tests;
mod arduino_ours;
#[cfg(test)]
mod arduino_places_tests;
mod arduino_tree;
mod args;
#[cfg(test)]
mod args_tests;
mod backup;
#[cfg(test)]
mod banned_tests;
#[cfg(test)]
mod bench_tests;
mod build;
mod build_arduino;
#[cfg(test)]
mod build_arduino_tests;
mod build_gateway;
mod build_host;
mod build_idf;
#[cfg(test)]
mod build_tests;
mod buildinfo;
mod call;
mod check;
mod esptool;
#[cfg(test)]
mod example_arduino_tests;
#[cfg(test)]
mod fakes;
#[cfg(test)]
mod fakes_arduino;
#[cfg(test)]
mod fakes_flash;
mod find;
#[cfg(test)]
mod find_tests;
mod flash;
#[cfg(test)]
mod flash_arduino_tests;
mod flash_dry;
mod flash_empty;
#[cfg(test)]
mod flash_empty_tests;
#[cfg(test)]
mod flash_fail_tests;
#[cfg(test)]
mod flash_fx;
mod flash_keep;
#[cfg(test)]
mod flash_keep_tests;
#[cfg(test)]
mod flash_run_tests;
mod flash_steps;
#[cfg(test)]
mod flash_tests;
mod flash_text;
mod flash_way;
mod flash_write;
mod fsx;
#[cfg(test)]
mod fsx_tests;
mod gateway_step;
#[cfg(test)]
mod gateway_tests;
mod generate;
#[cfg(test)]
mod generate_tests;
mod host;
#[cfg(test)]
mod host_tests;
mod idf_entry;
mod idf_env;
mod idf_image;
#[cfg(test)]
mod idf_image_tests;
mod key;
#[cfg(test)]
mod key_tests;
mod layout;
#[cfg(test)]
mod layout_tests;
mod link_step;
mod new;
mod new_files;
#[cfg(test)]
mod new_tests;
mod partitions;
mod ports;
mod probe;
#[cfg(test)]
mod probe_tests;
mod run;
mod said;
#[cfg(test)]
mod said_tests;
#[cfg(test)]
mod shell_tests;
mod specs;
mod specs_arduino;
mod specs_build;
mod specs_gateway;
mod stage;
mod standard;
mod template;
mod test_run;
#[cfg(test)]
mod testutil;
mod usage;
mod variant;
#[cfg(test)]
mod variant_tests;
mod watch;
#[cfg(test)]
mod watch_tests;

use args::{Cmd, parse};
use std::process::ExitCode;
use usage::USAGE;

/// Reads an environment variable.
fn env(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// Runs fw with these arguments and returns the exit code.
fn real_main(args: &[String]) -> u8 {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("fw: {e}\n\n{USAGE}");
            return 2;
        }
    };
    let exe = std::env::current_exe().ok();
    let exe_dir = exe.as_deref().and_then(std::path::Path::parent);
    let done = match a.cmd {
        Cmd::Help => {
            println!("{USAGE}");
            return 0;
        }
        Cmd::Version => {
            println!("fw {}", env!("CARGO_PKG_VERSION"));
            return 0;
        }
        Cmd::New => new::run(&a, exe_dir, &env),
        Cmd::Test => test_run::run(&a, exe_dir, &env),
        Cmd::Generate => generate::run(&a, exe_dir, &env),
        Cmd::Check => check::run(&a, exe_dir, &env),
        Cmd::Build => build::run(&a, exe_dir, &env),
        Cmd::Flash => flash::run(&a, exe_dir, &env),
        Cmd::Watch => watch::run(&a, exe_dir, &env),
        Cmd::KeyNew => key::new(&a),
    };
    match done {
        Ok(code) => u8::try_from(code).unwrap_or(2),
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(real_main(&args))
}
