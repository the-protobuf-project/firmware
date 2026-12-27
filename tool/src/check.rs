//! `fw check`: the wiring checks of the plugin, from the plugin's code.

use crate::args::Args;
use crate::find::{Where, find};
use crate::fsx::R;
use crate::generate::wiring;
use std::path::Path;

/// Runs the checks and prints every finding. Returns 0, or 1 when there is a finding.
pub fn run(a: &Args, exe_dir: Option<&Path>, env: &dyn Fn(&str) -> Option<String>) -> R<i32> {
    let w = Where {
        project: &a.project,
        exe_dir,
        env,
    };
    let tools = find(&["runtime"], &a.flags, &w)?;
    match wiring(&a.project, a.release, tools.get("runtime")) {
        Ok(w) => {
            println!(
                "fw: firmware.yaml is fine ({} wired part(s), board {}).",
                w.parts.len(),
                w.build.board.value
            );
            Ok(0)
        }
        Err(findings) => {
            eprintln!("{findings}");
            Ok(1)
        }
    }
}
