//! The command line, read by hand and strictly: an unknown word is an error.

use crate::specs::spec;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The command to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// `fw new`: write a new project.
    New,
    /// `fw test`: build the project for this computer and run its tests.
    Test,
    /// `fw generate`: make gen/ (and link.lock when asked).
    Generate,
    /// `fw check`: read firmware.yaml and print every finding.
    Check,
    /// `fw build`: build the project with its framework's own build.
    Build,
    /// `fw flash`: build, check the board, save its flash, write, restart.
    Flash,
    /// `fw watch`: show the board's console.
    Watch,
    /// `fw key new`: make the key of a device with encryption.
    KeyNew,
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
    /// `--build NAME`: which build of firmware.yaml (board-framework).
    pub build: Option<String>,
    /// `--port P`: the computer's serial port of the board.
    pub port: Option<String>,
    /// `--dry-run`: print every command in order and run none that touches a board.
    pub dry_run: bool,
    /// `--yes`: answer the question "Write?" (never the comparison of chip and flash).
    pub yes: bool,
    /// `--lose-owner-and-settings`: write although the data stored on the board is lost, and empty nvs then.
    pub lose: bool,
    /// `--image`: also make the flashable image (ESP-IDF's own bin step).
    pub image: bool,
    /// `--gateway`: build the gateway of the project and not its firmware; for `fw new`, a project that has one.
    pub gateway: bool,
    /// The tool flags given, by id (`protoc`, `nanopb-dir`, ...), `wiring` (variant.rs), and those of `fw new` (new.rs).
    pub flags: BTreeMap<String, String>,
}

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
        Some("new") => Cmd::New,
        Some("test") => Cmd::Test,
        Some("generate") => Cmd::Generate,
        Some("check") => Cmd::Check,
        Some("build") => Cmd::Build,
        Some("flash") => Cmd::Flash,
        Some("watch") => Cmd::Watch,
        Some("key") => match it.next().map(String::as_str) {
            Some("new") => Cmd::KeyNew,
            _ => return Err("the command is `fw key new`.".into()),
        },
        None | Some("help" | "--help" | "-h") => Cmd::Help,
        Some("version" | "--version" | "-V") => Cmd::Version,
        Some(other) => {
            return Err(format!(
                "unknown command `{other}`. The commands are new, generate, check, build, test, flash, watch, key new, help, version."
            ));
        }
    };
    let mut a = Args {
        cmd,
        project: PathBuf::from("."),
        check: false,
        update_lock: false,
        release: false,
        build: None,
        port: None,
        dry_run: false,
        yes: false,
        lose: false,
        image: false,
        gateway: false,
        flags: BTreeMap::new(),
    };
    while let Some(word) = it.next() {
        if cmd == Cmd::New && !word.starts_with("--") && !a.flags.contains_key("name") {
            a.flags.insert("name".into(), word.clone());
            continue;
        }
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
                on(matches!(
                    cmd,
                    Cmd::Generate | Cmd::Check | Cmd::Build | Cmd::Flash
                ))?;
                a.release = true
            }
            "dry-run" => {
                on(matches!(cmd, Cmd::Flash | Cmd::Watch))?;
                a.dry_run = true
            }
            "yes" => {
                on(cmd == Cmd::Flash)?;
                a.yes = true
            }
            "lose-owner-and-settings" => {
                on(cmd == Cmd::Flash)?;
                a.lose = true
            }
            "image" => {
                on(cmd == Cmd::Build)?;
                a.image = true
            }
            "gateway" => {
                on(matches!(cmd, Cmd::Build | Cmd::New))?;
                a.gateway = true
            }
            _ => {
                let known = match name {
                    "build" => matches!(cmd, Cmd::Build | Cmd::Flash | Cmd::Watch),
                    "port" => matches!(cmd, Cmd::Flash | Cmd::Watch),
                    "board" | "language" | "framework" => cmd == Cmd::New,
                    "wiring" => !matches!(cmd, Cmd::New | Cmd::Test | Cmd::KeyNew),
                    "project" => true,
                    n => cmd != Cmd::KeyNew && spec(n).is_some(),
                };
                if !known || matches!(cmd, Cmd::Help | Cmd::Version) {
                    return Err(format!("unknown flag `--{name}`. Run `fw help`."));
                }
                let v = match inline {
                    Some(v) => v.to_owned(),
                    None => it
                        .next()
                        .cloned()
                        .ok_or(format!("the flag --{name} needs a value."))?,
                };
                match name {
                    "project" => a.project = PathBuf::from(v),
                    "build" => a.build = Some(v),
                    "port" => a.port = Some(v),
                    _ => {
                        a.flags.insert(name.to_owned(), v);
                    }
                }
            }
        }
    }
    if a.check && a.update_lock {
        return Err("--check writes nothing, so it cannot go with --update-lock.".into());
    }
    Ok(a)
}
