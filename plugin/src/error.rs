//! The one error type of the plugin. Every message names the file, the line
//! and the key, and says what to do, so a beginner can act on it.

use std::fmt;

/// A place in a file: the file as the owner named it, a line and a column.
/// A column of 0 means the whole line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loc {
    /// The file, as the parameter wiring= gave it.
    pub file: String,
    /// The line, counted from 1.
    pub line: usize,
    /// The column, counted from 1, or 0 when the message is about the line.
    pub col: usize,
}

impl fmt::Display for Loc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.file, self.line)?;
        if self.col > 0 {
            write!(f, ":{}", self.col)?;
        }
        Ok(())
    }
}

/// Everything that can go wrong with a plugin parameter, with firmware.yaml
/// or with the wiring it describes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A plugin parameter is missing, unknown or names a file that cannot be used.
    Param {
        /// The parameter, such as "wiring".
        name: String,
        /// What is wrong and what to do.
        why: String,
    },
    /// The file is outside the subset of YAML that the reader accepts.
    Syntax {
        /// The line and column.
        at: Loc,
        /// What the reader did not accept.
        why: String,
    },
    /// A key that firmware.yaml does not know.
    UnknownKey {
        /// The line of the key.
        at: Loc,
        /// The key with its parents, such as "wiring.led.pinn".
        path: String,
        /// The known key nearest to it, if one is near.
        near: Option<String>,
        /// Every key that is allowed in that place.
        known: Vec<String>,
    },
    /// A key that must be there is not.
    MissingKey {
        /// The line of the block that lacks it.
        at: Loc,
        /// The missing key with its parents.
        path: String,
        /// What to write.
        hint: String,
    },
    /// A value of the wrong kind or outside the allowed words.
    BadValue {
        /// The line of the value.
        at: Loc,
        /// The key with its parents.
        path: String,
        /// What is allowed.
        want: String,
        /// What the file says.
        got: String,
    },
    /// A pin that is missing or still "unknown".
    PinNotSet {
        /// The line of the pin, or of the part when the key is missing.
        at: Loc,
        /// The pin key, such as "wiring.led.pin".
        path: String,
    },
    /// Two parts on one pin.
    PinTwice {
        /// The line of the second part's pin.
        at: Loc,
        /// The second part's pin key.
        path: String,
        /// The first part that uses the pin.
        first: String,
        /// The pin number.
        pin: u32,
    },
    /// An output with no safe value.
    NoSafe {
        /// The line of the part.
        at: Loc,
        /// The part's key, such as "wiring.led".
        path: String,
    },
    /// An output that needs the link and has no hold time limit.
    NoHold {
        /// The line of needs_link.
        at: Loc,
        /// The part's key.
        path: String,
    },
    /// An output that needs the link and has no external pull.
    NoPull {
        /// The line of needs_link.
        at: Loc,
        /// The part's key.
        path: String,
    },
    /// An external pull that is not the safe level.
    PullNotSafe {
        /// The line of external_pull.
        at: Loc,
        /// The external_pull key.
        path: String,
        /// The pull, "up" or "down".
        pull: String,
        /// The safe level, "high" or "low".
        safe: String,
    },
    /// A board that the runtime checkout has no folder for.
    NoBoard {
        /// The line of the board.
        at: Loc,
        /// The board's name.
        board: String,
        /// The folders that were looked for.
        looked: Vec<String>,
    },
    /// More of something than the device library holds.
    Limit {
        /// The line of the one that does not fit.
        at: Loc,
        /// Its key, such as "wiring.l8".
        path: String,
        /// What it is, such as "part" or "button".
        what: &'static str,
        /// How many the device holds.
        limit: usize,
        /// Which one it is, counted from 1.
        n: usize,
        /// Where the limit is written, and what to do.
        why: &'static str,
    },
    /// A development switch in a release build.
    DevInRelease {
        /// The line of the switch.
        at: Loc,
        /// The key, such as "dev_open_radio".
        path: String,
        /// The value that is refused.
        value: String,
    },
}
