//! `fw flash`: the ten stages of the design (E), for the ESP32-S3. It never
//! writes before stage 7, never changes secure boot or flash encryption, never
//! goes on after a stop. Everything that touches the board is a vendor program.

use crate::args::Args;
use crate::build::{Built, Gate, generate_gate, make};
use crate::buildinfo::BuildInfo;
use crate::call::Say;
use crate::esptool::Esptool;
use crate::find::{Where, find};
use crate::flash_dry::plan;
use crate::flash_steps::{Go, compare, find_board, security};
use crate::flash_write::{save, tail, write};
use crate::fsx::R;
use crate::idf_env::{ENTRY_NEEDS, IDF_NEEDS, Idf, defines};
use std::path::{Path, PathBuf};

/// What `fw flash` takes from the outside, so that a test can stand in for each.
pub struct Hooks<'a> {
    /// The folder that holds the serial port names (`/dev`).
    pub dev: PathBuf,
    /// The time, in seconds since 1970 (it names the backup).
    pub now: &'a dyn Fn() -> u64,
    /// Asks a question; `None` when there is no terminal to ask on.
    pub confirm: &'a dyn Fn(&str) -> Option<bool>,
    /// The check that the generated files are current.
    pub gate: Gate<'a>,
}

/// The fixed facts of one run.
pub struct Fl<'a> {
    /// The command line.
    pub a: &'a Args,
    /// The project folder, absolute.
    pub project: PathBuf,
    /// The ESP-IDF tools.
    pub idf: Idf,
    /// esptool, with its version known.
    pub et: Esptool,
    /// The -D variables for the project's entry.
    pub defines: Vec<String>,
    /// The outside.
    pub h: &'a Hooks<'a>,
}

/// Asks on the terminal; `None` when stdin is not a terminal.
fn ask(q: &str) -> Option<bool> {
    use std::io::{BufRead, IsTerminal, Write};
    if !std::io::stdin().is_terminal() {
        return None;
    }
    print!("{q}");
    std::io::stdout().flush().ok()?;
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).ok()?;
    Some(matches!(
        line.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

/// Runs `fw flash` with the real outside. Returns the exit code.
pub fn run(a: &Args, exe_dir: Option<&Path>, env: &dyn Fn(&str) -> Option<String>) -> R<i32> {
    let gate = generate_gate(exe_dir, env);
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    };
    let h = Hooks {
        dev: PathBuf::from("/dev"),
        now: &now,
        confirm: &ask,
        gate: &gate,
    };
    flow(a, exe_dir, env, &h, &mut Say::new(true))
}

/// The stages, in order. A stop returns exit code 1 with the reason said; a failure is an error.
pub fn flow(
    a: &Args,
    exe_dir: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
    h: &Hooks,
    say: &mut Say,
) -> R<i32> {
    let w = Where {
        project: &a.project,
        exe_dir,
        env,
    };
    let ids: Vec<&str> = [IDF_NEEDS, ENTRY_NEEDS].concat();
    let tools = find(&ids, &a.flags, &w)?;
    let project = std::path::absolute(&a.project).map_err(|e| format!("fw: project: {e}"))?;
    let idf = Idf::from(&tools)?;
    let mut et = Esptool::locate(&tools, &idf, &project)?;
    et.detect()?;
    let fl = Fl {
        a,
        project,
        idf,
        et,
        defines: defines(&tools),
        h,
    };
    if a.dry_run {
        return plan(&fl, exe_dir, env, say);
    }
    say.line("fw flash, stage 1 of 10: the build (with the flashable image)");
    let made = match make(a, exe_dir, env, h.gate, true, say)? {
        Built::Done(i) => i,
        Built::Stop(code) => return Ok(code),
    };
    let info: BuildInfo = BuildInfo::read(&made.out)?;
    let Go::On(board) = find_board(&fl, say)? else {
        return Ok(1);
    };
    let Go::On(sec) = security(&fl, &board, say)? else {
        return Ok(1);
    };
    let Go::On(plan_to) = compare(&fl, &board, &sec, &info, say)? else {
        return Ok(1);
    };
    let backup = save(&fl, &board, &plan_to, say)?;
    write(&fl, &info, &board, &backup, say)?;
    tail(&fl, &info, &board, &backup, say);
    Ok(0)
}
