//! The words of each error: what is wrong, where, and what to do.

use crate::error::Error;
use std::fmt;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Param { name, why } => write!(f, "parameter {name}: {why}"),
            Error::Syntax { at, why } => write!(f, "{at}: {why}"),
            Error::UnknownKey {
                at,
                path,
                near,
                known,
            } => {
                write!(f, "{at}: unknown key {path}.")?;
                match near {
                    Some(n) => write!(f, " The nearest known key is `{n}`."),
                    None => write!(f, " The keys here are: {}.", known.join(", ")),
                }
            }
            Error::MissingKey { at, path, hint } => write!(f, "{at}: {path} is not set. {hint}"),
            Error::BadValue {
                at,
                path,
                want,
                got,
            } => {
                write!(f, "{at}: {path} must be {want}, not `{got}`.")
            }
            Error::PinNotSet { at, path } => write!(
                f,
                "{at}: {path} is not set. Look up the pin of this part on your board and write its GPIO number here."
            ),
            Error::PinTwice {
                at,
                path,
                first,
                pin,
            } => write!(
                f,
                "{at}: {path} is pin {pin}, and part `{first}` already uses it. Give each part its own pin."
            ),
            Error::NoSafe { at, path } => write!(
                f,
                "{at}: {path} is an output with no safe value. Add `safe: off` (or `safe: on`): the level the pin has at start and when the link is lost."
            ),
            Error::NoHold { at, path } => write!(
                f,
                "{at}: {path}.needs_link is true but max_hold_ms is not set. Write the longest time in ms that the output may be held without a new write."
            ),
            Error::NoPull { at, path } => write!(
                f,
                "{at}: {path}.needs_link is true but external_pull is not set. Fit a resistor on the board that holds the safe level and write `external_pull: up` or `down`."
            ),
            Error::PullNotSafe {
                at,
                path,
                pull,
                safe,
            } => write!(
                f,
                "{at}: {path} is `{pull}` but the safe level is {safe}. The resistor must hold the safe level: change the resistor or the safe value."
            ),
            Error::NoBoard { at, board, looked } => write!(
                f,
                "{at}: build.board `{board}` has no folder in the runtime checkout. Looked for: {}. Check the spelling of the board.",
                looked.join(", ")
            ),
            Error::Limit {
                at,
                path,
                what,
                limit,
                n,
                why,
            } => write!(
                f,
                "{at}: {path} is {what} number {n}, and a device holds {limit} at most ({why})."
            ),
            Error::DevInRelease { at, path, value } => write!(
                f,
                "{at}: {path} is `{value}`, which a release build refuses. Set it back to its safe value, or build without --release."
            ),
        }
    }
}

impl std::error::Error for Error {}

/// Joins several errors into the text of one plugin error, one per line.
pub fn join(errors: &[Error]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}
