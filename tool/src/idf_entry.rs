//! What the project's own ESP-IDF entry gets from fw (the -D variables) and the
//! `idf.py` commands that fw may call.

use crate::find::Tools;

/// The tools that the project's entry reads (it takes them as -D variables): the
/// runtime-cpp checkout (optional) and nanopb.
pub const ENTRY_NEEDS: &[&str] = &["runtime", "nanopb-dir"];

/// The -D variables that fw hands to the project's entry: where runtime-cpp and nanopb are.
pub fn defines(t: &Tools) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(p) = t.get("runtime") {
        v.push(format!("-DTPP_RUNTIME_CPP={}", p.display()));
    }
    if let Some(p) = t.get("nanopb-dir") {
        v.push(format!("-DTPP_NANOPB_DIR={}", p.display()));
    }
    v
}

/// The `idf.py` commands fw may call (the allow-list of the design; `build` is run
/// as cmake calls, see `Idf::configure` and `Idf::build`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdfVerb {
    /// Writes the image to the board.
    Flash,
    /// Shows the console of the board.
    Monitor,
}

impl IdfVerb {
    /// The word on the command line.
    pub fn name(self) -> &'static str {
        match self {
            IdfVerb::Flash => "flash",
            IdfVerb::Monitor => "monitor",
        }
    }
}
