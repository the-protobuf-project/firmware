//! The build checks of the wiring (safety-and-faults.md, part 9, "Checked
//! twice"). Each failure is one error that names the file, the line and the
//! key. The checks that need the board's pin table (refused pins, strapping
//! pins, wake pins) wait for that table.

use crate::error::Error;
use crate::model::{Level, Part, Pin, Role, Wiring};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The folders of a board in the runtime checkout, below its root.
pub const BOARD_DIRS: &[&str] = &["firmware/boards", "link/platforms/boards"];

/// What the build asks of the checks.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    /// True for a release build: the development switches must be off.
    pub release: bool,
    /// The runtime-cpp checkout; when given, the board must have a folder in it.
    pub runtime: Option<PathBuf>,
}

/// Returns the level of the safe value: "on" is the active level.
pub fn safe_level(p: &Part) -> Option<Level> {
    p.safe.as_ref().map(|s| match (s.value, p.active) {
        (true, Level::High) | (false, Level::Low) => Level::High,
        _ => Level::Low,
    })
}

/// Returns the word of a level.
pub fn level_word(l: Level) -> &'static str {
    if l == Level::High { "high" } else { "low" }
}

/// Checks one part, and records its pin in used to find a pin used twice.
fn part<'a>(p: &'a Part, used: &mut BTreeMap<u32, &'a str>, out: &mut Vec<Error>) {
    let path = format!("wiring.{}", p.name);
    if let Some(k) = p.kind.as_ref().filter(|k| k.value == "unknown") {
        let hint = "Set it to the chip's part when it is chosen.".to_owned();
        out.push(Error::MissingKey {
            at: k.at.clone(),
            path: format!("{path}.kind"),
            hint,
        });
    }
    if p.kind.as_ref().is_some_and(|k| k.value == "ws2812") && p.active == Level::Low {
        out.push(Error::BadValue {
            at: p.at.clone(),
            path: format!("{path}.active"),
            want: "high for kind ws2812 (an addressable LED has no active level)".into(),
            got: "low".into(),
        });
    }
    if let Some(hz) = p.pwm_hz.as_ref().filter(|h| {
        !(crate::emit_parts::MIN_PWM_HZ..=crate::emit_parts::MAX_PWM_HZ).contains(&h.value)
    }) {
        out.push(Error::BadValue {
            at: hz.at.clone(),
            path: format!("{path}.pwm_hz"),
            want: format!(
                "a frequency from {} to {} Hz, the range of the chip's PWM",
                crate::emit_parts::MIN_PWM_HZ,
                crate::emit_parts::MAX_PWM_HZ
            ),
            got: hz.value.to_string(),
        });
    }
    match &p.pin {
        Some(pin) => match pin.value {
            Pin::Number(n) => {
                if let Some(first) = used.insert(n, &p.name) {
                    out.push(Error::PinTwice {
                        at: pin.at.clone(),
                        path: format!("{path}.pin"),
                        first: first.into(),
                        pin: n,
                    });
                    used.insert(n, first);
                }
            }
            Pin::Unknown => out.push(Error::PinNotSet {
                at: pin.at.clone(),
                path: format!("{path}.pin"),
            }),
        },
        None => out.push(Error::PinNotSet {
            at: p.at.clone(),
            path: format!("{path}.pin"),
        }),
    }
    if p.role == Role::Output && p.safe.is_none() {
        out.push(Error::NoSafe {
            at: p.at.clone(),
            path: path.clone(),
        });
    }
    if let Some(h) = p.max_hold_ms.as_ref().filter(|_| p.role != Role::Output) {
        out.push(Error::BadValue {
            at: h.at.clone(),
            path: format!("{path}.max_hold_ms"),
            want: "left out: only an output (led, output, dimmer) has a hold time".into(),
            got: h.value.to_string(),
        });
    }
    if !p.needs_link.value {
        return;
    }
    let at = p.needs_link.at.clone();
    if p.max_hold_ms.is_none() {
        out.push(Error::NoHold {
            at: at.clone(),
            path: path.clone(),
        });
    }
    match (&p.external_pull, safe_level(p)) {
        (None, _) => out.push(Error::NoPull { at, path }),
        (Some(pull), Some(safe)) if pull.value != safe => out.push(Error::PullNotSafe {
            at: pull.at.clone(),
            path: format!("{path}.external_pull"),
            pull: if pull.value == Level::High {
                "up"
            } else {
                "down"
            }
            .into(),
            safe: level_word(safe).into(),
        }),
        _ => {}
    }
}

/// Runs every check and returns every error found, in the order of the file.
pub fn check(w: &Wiring, rules: &Rules) -> Vec<Error> {
    let mut out = Vec::new();
    if let Some(root) = &rules.runtime {
        let b = &w.build.board;
        let found = BOARD_DIRS
            .iter()
            .any(|d| root.join(d).join(&b.value).is_dir());
        if !found {
            let looked = BOARD_DIRS
                .iter()
                .map(|d| format!("{d}/{}", b.value))
                .collect();
            out.push(Error::NoBoard {
                at: b.at.clone(),
                board: b.value.clone(),
                looked,
            });
        }
    }
    if let Some(root) = &rules.runtime {
        crate::check_pins::check(w, root, &mut out);
    }
    crate::limits::check(w, &mut out);
    let mut used = BTreeMap::new();
    for p in &w.parts {
        part(p, &mut used, &mut out);
    }
    if rules.release {
        let s = &w.switches;
        let on = [
            ("dev_open_radio", &s.dev_open_radio, "true"),
            ("dev_identity", &s.dev_identity, "true"),
            ("pins", &s.pins_open, "open"),
        ];
        for (key, sw, shown) in on.into_iter().filter(|(_, sw, _)| sw.value) {
            out.push(Error::DevInRelease {
                at: sw.at.clone(),
                path: key.into(),
                value: shown.into(),
            });
        }
        for t in w.build.transports.iter().filter(|t| t.value == "memory") {
            out.push(Error::DevInRelease {
                at: t.at.clone(),
                path: "build.transports".into(),
                value: "memory".into(),
            });
        }
    }
    out
}
