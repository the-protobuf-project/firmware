//! The folder config/ of a project: the ini files that configure the firmware.
//! A project without the folder says these things in firmware.yaml, as before.
//! PlatformIO reads the same files, so the two builds make the same firmware.

use crate::config_topics::{TOPICS, Topic, variable};
use crate::error::{Error, Loc};
use crate::ini::{Section, parse};
use crate::keys::nearest;
use crate::model::At;
use std::collections::BTreeMap;
use std::path::Path;

/// The folder, beside firmware.yaml.
pub const FOLDER: &str = "config";
/// The one file for this computer only. PlatformIO reads it, git does not; it may not configure the firmware.
pub const LOCAL: &str = "local.ini";

/// The checked configuration: every key of every topic has a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The values by topic and key, such as ("usb", "port").
    values: BTreeMap<(&'static str, &'static str), At<String>>,
}

impl Config {
    /// The value of a key with its place. The key must be one of the table.
    pub(crate) fn at(&self, topic: &'static str, key: &'static str) -> &At<String> {
        &self.values[&(topic, key)]
    }
    /// The value of a key of the table.
    pub fn get(&self, topic: &'static str, key: &'static str) -> &str {
        &self.at(topic, key).value
    }
    /// The -D variables of the build, one for each key.
    pub fn defines(&self) -> Vec<String> {
        self.values
            .iter()
            .map(|((t, k), v)| format!("-D{}={}", variable(t, k), v.value))
            .collect()
    }
}

/// Builds the error of a whole file.
fn whole(file: &str, why: String) -> Error {
    Error::Syntax {
        at: Loc {
            file: file.into(),
            line: 1,
            col: 0,
        },
        why,
    }
}

/// Reads one topic from its section into out.
fn topic(
    t: &'static Topic,
    file: &str,
    sections: &[Section],
    out: &mut Config,
) -> Result<(), Error> {
    if let Some(s) = sections.iter().find(|s| s.name.value != t.name) {
        return Err(Error::UnknownKey {
            at: s.name.at.clone(),
            path: format!("[{}]", s.name.value),
            near: Some(format!("[{}]", t.name)),
            known: Vec::new(),
        });
    }
    let Some(s) = sections.first() else {
        return Err(whole(file, format!("the section [{}] is missing.", t.name)));
    };
    let known: Vec<&str> = t.keys.iter().map(|k| k.name).collect();
    for (key, value) in &s.entries {
        let path = format!("[{}] {}", t.name, key.value);
        let Some(k) = t.keys.iter().find(|k| k.name == key.value) else {
            return Err(Error::UnknownKey {
                at: key.at.clone(),
                path,
                near: nearest(&key.value, &known).map(str::to_owned),
                known: known.iter().map(|k| (*k).to_owned()).collect(),
            });
        };
        if !k.kind.accepts(&value.value) {
            return Err(Error::BadValue {
                at: value.at.clone(),
                path,
                want: k.kind.want(),
                got: value.value.clone(),
            });
        }
        out.values.insert((t.name, k.name), value.clone());
    }
    match t
        .keys
        .iter()
        .find(|k| !out.values.contains_key(&(t.name, k.name)))
    {
        Some(k) => Err(Error::MissingKey {
            at: s.name.at.clone(),
            path: format!("[{}] {}", t.name, k.name),
            hint: format!("Write `{} = ...`: {}.", k.name, k.kind.want()),
        }),
        None => Ok(()),
    }
}

/// Refuses a local.ini that configures the firmware. PlatformIO's own syntax is wider than ini.rs, so only its sections are looked at.
fn local(file: &str, text: &str) -> Result<(), Error> {
    for (i, line) in text.lines().enumerate() {
        if line.starts_with('[') && !line.starts_with("[env:") {
            return Err(Error::BadValue {
                at: Loc {
                    file: file.into(),
                    line: i + 1,
                    col: 0,
                },
                path: "a section of local.ini".into(),
                want:
                    "[env:...]: the file is for this computer only, and fw does not build with it"
                        .into(),
                got: line.trim_end().into(),
            });
        }
    }
    Ok(())
}

/// Reads the files, given by their names in config/ and their texts. prefix goes in front of the names in the messages, such as "config/".
pub fn read(prefix: &str, files: &BTreeMap<String, String>) -> Result<Config, Error> {
    let shown = |name: &str| format!("{prefix}{name}");
    let names: Vec<String> = TOPICS.iter().map(|t| format!("{}.ini", t.name)).collect();
    for (name, text) in files {
        if name == LOCAL {
            local(&shown(name), text)?;
        } else if !names.contains(name) {
            let near = nearest(name, &names.iter().map(String::as_str).collect::<Vec<_>>())
                .map_or(String::new(), |n| format!(" Did you mean {n}?"));
            return Err(whole(
                &shown(name),
                format!(
                    "fw knows no such file.{near} The files are {} and, for this computer only, {LOCAL}.",
                    names.join(", ")
                ),
            ));
        }
    }
    let mut out = Config {
        values: BTreeMap::new(),
    };
    for (t, name) in TOPICS.iter().zip(&names) {
        let file = shown(name);
        let Some(text) = files.get(name) else {
            if !t.absent.is_empty() {
                let at = Loc {
                    file,
                    line: 1,
                    col: 0,
                };
                for (k, v) in t.keys.iter().zip(t.absent) {
                    let (value, at) = ((*v).to_owned(), at.clone());
                    out.values.insert((t.name, k.name), At { value, at });
                }
                continue;
            }
            return Err(whole(
                &file,
                "the file is missing. A project with the folder config/ has one file for each topic; `fw new` in another folder writes a good one to copy.".into(),
            ));
        };
        topic(t, &file, &parse(&file, text)?, &mut out)?;
    }
    crate::config_check::agree(&out)?;
    Ok(out)
}

/// Reads config/ beside the firmware file `wiring`; None when the project has no such folder.
pub fn load(wiring: &str) -> Result<Option<Config>, String> {
    let base = Path::new(wiring).parent().unwrap_or(Path::new(""));
    let dir = base.join(FOLDER);
    if !dir.is_dir() {
        return Ok(None);
    }
    let fail = |e: std::io::Error| format!("cannot read `{}`: {e}.", dir.display());
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(&dir).map_err(fail)? {
        let entry = entry.map_err(fail)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".ini") {
            files.insert(name, std::fs::read_to_string(entry.path()).map_err(fail)?);
        }
    }
    let prefix = format!("{}/", dir.display());
    read(&prefix, &files).map(Some).map_err(|e| e.to_string())
}
