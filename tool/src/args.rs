//! The command line, read by hand and strictly: an unknown word is an error.

use crate::specs::spec;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The command to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// `fw generate`: make gen/ (and link.lock when asked).
    Generate,
    /// `fw check`: read firmware.yaml and print every finding.
    Check,
    /// `fw help`: print the usage.
    Help,
    /// `fw version`: print the version.
    Version,
}

/// What the command line said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Args {
    /// The command.
    pub cmd: Cmd,
    /// The project folder (default: the current folder).
    pub project: PathBuf,
    /// `--check` of generate: write nothing, say whether gen/ is current.
    pub check: bool,
    /// `--update-lock`: let the plugin append rows to link.lock.
    pub update_lock: bool,
    /// `--release`: a release build, so development switches are refused.
    pub release: bool,
    /// The tool flags given, by id (`protoc`, `nanopb-dir`, ...).
    pub flags: BTreeMap<String, String>,
}

/// The usage text.
pub const USAGE: &str = "\
usage: fw generate [--project DIR] [--check] [--update-lock] [--release] [TOOL FLAGS]
       fw check    [--project DIR] [--release] [--runtime DIR]
       fw help | fw version

generate  makes gen/ (Link for the device and the host, nanopb, the wiring table)
          --check        write nothing; exit 1 when gen/ or link.lock is not current
          --update-lock  append the rows of new methods to link.lock (first run)
check     reads firmware.yaml and prints every finding; exit 1 when there is one

Tool flags (each also has a variable; see README.md): --protoc, --protoc-gen-link,
--protoc-gen-firmware, --nanopb-dir, --python, --inc-google, --inc-buf, --fw-proto,
--runtime. Exit codes: 0 fine, 1 findings or stale files, 2 a wrong call or a failure.";

/// Splits `--name=value` into its two parts.
fn split(word: &str) -> (&str, Option<&str>) {
    match word.split_once('=') {
        Some((n, v)) => (n, Some(v)),
        None => (word, None),
    }
}

/// Reads the arguments (without the program name).
pub fn parse(args: &[String]) -> Result<Args, String> {
    let mut it = args.iter();
    let cmd = match it.next().map(String::as_str) {
        Some("generate") => Cmd::Generate,
        Some("check") => Cmd::Check,
        None | Some("help" | "--help" | "-h") => Cmd::Help,
        Some("version" | "--version" | "-V") => Cmd::Version,
        Some(other) => {
            return Err(format!(
                "unknown command `{other}`. The commands are generate, check, help, version."
            ));
        }
    };
    let mut a = Args {
        cmd,
        project: PathBuf::from("."),
        check: false,
        update_lock: false,
        release: false,
        flags: BTreeMap::new(),
    };
    while let Some(word) = it.next() {
        let (name, inline) = split(word);
        let name = name
            .strip_prefix("--")
            .ok_or(format!("unexpected argument `{word}`."))?;
        let on = |allowed: bool| -> Result<(), String> {
            if allowed && inline.is_none() {
                Ok(())
            } else {
                Err(format!(
                    "the flag --{name} is not valid here or takes no value."
                ))
            }
        };
        match name {
            "check" => {
                on(cmd == Cmd::Generate)?;
                a.check = true
            }
            "update-lock" => {
                on(cmd == Cmd::Generate)?;
                a.update_lock = true
            }
            "release" => {
                on(matches!(cmd, Cmd::Generate | Cmd::Check))?;
                a.release = true
            }
            _ => {
                let known = name == "project" || spec(name).is_some();
                if !known || !matches!(cmd, Cmd::Generate | Cmd::Check) {
                    return Err(format!("unknown flag `--{name}`. Run `fw help`."));
                }
                let v = match inline {
                    Some(v) => v.to_owned(),
                    None => it
                        .next()
                        .cloned()
                        .ok_or(format!("the flag --{name} needs a value."))?,
                };
                if name == "project" {
                    a.project = PathBuf::from(v);
                } else {
                    a.flags.insert(name.to_owned(), v);
                }
            }
        }
    }
    if a.check && a.update_lock {
        return Err("--check writes nothing, so it cannot go with --update-lock.".into());
    }
    Ok(a)
}
