//! The keys that firmware.yaml knows, and the nearest known key to a typo.

use crate::error::{Error, Loc};
use crate::yaml::Entry;

/// Keys at the top of the file.
pub const TOP: &[&str] = &[
    "firmware",
    "name",
    "proto",
    "language",
    "build",
    "wiring",
    "claim",
    "encryption",
    "settings",
    "power",
    "beacon",
    "link",
    "dev_open_radio",
    "dev_identity",
    "pins",
    "find",
    "device_service",
    "libraries",
    "gateway",
];
/// Keys of the find: block.
pub const FIND: &[&str] = &["name", "apple", "android", "fast_pair"];
/// Keys of the build: block.
pub const BUILD: &[&str] = &["board", "framework", "transports"];
/// Keys of one part under wiring:.
pub const PART: &[&str] = &[
    "part",
    "kind",
    "pin",
    "active",
    "safe",
    "external_pull",
    "needs_link",
    "max_hold_ms",
    "pull",
    "debounce_ms",
    "pwm_hz",
];
/// Keys of the encryption: block.
pub const ENCRYPTION: &[&str] = &["key_id"];
/// Keys of the power: block.
pub const POWER: &[&str] = &["deepest", "deep_sleep_min_ms", "bound_ms"];
/// Keys of the beacon: block.
pub const BEACON: &[&str] = &["when", "bursts", "interval_ms", "format"];
/// Keys of the link: block.
pub const LINK: &[&str] = &[
    "mode",
    "idle_close_s",
    "link_wait_s",
    "link_quiet_ms",
    "link_backoff_s",
    "link_backoff_max_s",
];

/// Returns the number of single-character edits between two words.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let old = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(old + 1);
            prev = old;
        }
    }
    row[b.len()]
}

/// Returns the known word nearest to word, if one is near enough to be a typo.
pub fn nearest<'a>(word: &str, known: &[&'a str]) -> Option<&'a str> {
    let limit = 2.max(word.chars().count() / 3);
    known
        .iter()
        .map(|k| (distance(word, k), *k))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, k)| k)
}

/// Fails on the first entry whose key is not in known. path is the key of the
/// block, such as "wiring.led", or empty at the top.
pub fn check(file: &str, path: &str, entries: &[Entry], known: &[&str]) -> Result<(), Error> {
    for e in entries {
        if !known.contains(&e.key.as_str()) {
            let full = if path.is_empty() {
                e.key.clone()
            } else {
                format!("{path}.{}", e.key)
            };
            return Err(Error::UnknownKey {
                at: Loc {
                    file: file.into(),
                    line: e.pos.line,
                    col: e.pos.col,
                },
                path: full,
                near: nearest(&e.key, known).map(str::to_owned),
                known: known.iter().map(|k| (*k).to_owned()).collect(),
            });
        }
    }
    Ok(())
}
