//! The standard commands (device_service: true, and the claim) travel in Link's method id 32, Device.ExecuteCommand. A project that has its own link.lock
//! must have that method at id 32: when the lock gives id 32 to a method of the project, the phone's standard commands would call the wrong method.

use std::path::Path;

/// The method that the standard commands use, at id 32 of every lock.
const COMMAND: &str = "tpp.firmware.v1.Device.ExecuteCommand";

/// Returns the name of the method at id 32 in the text of a link.lock, or None when it has none.
pub fn method_32(lock: &str) -> Option<String> {
    let mut id = None;
    for line in lock.lines() {
        let t = line.trim_start().trim_start_matches("- ");
        if let Some(v) = t.strip_prefix("id:") {
            id = v.trim().parse::<u32>().ok();
        } else if let Some(v) = t.strip_prefix("name:")
            && id == Some(32)
        {
            return Some(v.trim().to_owned());
        }
    }
    None
}

/// Returns the line (counted from 1) of a top-level key in the text of firmware.yaml, or 1.
fn line_of(text: &str, key: &str) -> usize {
    let at =
        |l: &str| l.trim_start_matches("- ").starts_with(&format!("{key}:")) && !l.starts_with(' ');
    text.lines().position(at).map_or(1, |i| i + 1)
}

/// Checks the project's link.lock (beside firmware.yaml) against device_service and claim; Ok when there is no lock, or the project has no proto of its own.
pub fn check(wiring: &str, text: &str, w: &crate::model::Wiring) -> Result<(), String> {
    if w.proto.is_empty() || !(w.device_service || w.claim.is_some()) {
        return Ok(());
    }
    let lock = Path::new(wiring)
        .parent()
        .unwrap_or(Path::new(""))
        .join("link.lock");
    let Ok(lock_text) = std::fs::read_to_string(&lock) else {
        return Ok(());
    };
    let Some(own) = method_32(&lock_text).filter(|m| m != COMMAND) else {
        return Ok(());
    };
    let (key, line) = if w.device_service {
        ("device_service", line_of(text, "device_service"))
    } else {
        ("claim", line_of(text, "claim"))
    };
    let lock_shown = lock
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let fix = if w.device_service {
        "Put the standard service in the project's proto and regenerate the lock (delete link.lock and run fw generate --update-lock), so that id 32 is the standard command."
    } else {
        "Write `device_service: true` and regenerate the lock (delete link.lock and run fw generate --update-lock), or take claim: out."
    };
    Err(format!(
        "{wiring}:{line}: {key} needs Link's method id 32 to be {COMMAND}, but {lock_shown} gives id 32 to `{own}`. {fix}"
    ))
}
