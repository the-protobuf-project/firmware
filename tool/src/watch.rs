//! `fw watch`: shows the board's console with ESP-IDF's `idf.py monitor`. It
//! prints the command first. With `--dry-run` it prints it and does nothing
//! else. The real run opens the board's port; it waits for the owner's board.

use crate::args::Args;
use crate::buildinfo::FILE;
use crate::call::Say;
use crate::find::{Where, find};
use crate::flash_way::{NO_WATCH, is_arduino};
use crate::fsx::R;
use crate::idf_env::{IDF_NEEDS, Idf, IdfVerb};
use crate::ports::candidates;
use crate::variant::Variant;
use std::fs;
use std::path::{Path, PathBuf};

/// The Python module behind `idf.py monitor`; ESP-IDF's installer brings it, a bare copy of ESP-IDF does not.
const PACKAGE: &str = "esp_idf_monitor";

/// Finds the build folder: `--build NAME`, or the one folder of `build/` that holds a fw-build.json.
fn build_dir(a: &Args, project: &Path) -> Result<PathBuf, String> {
    let base = project.join("build");
    let variant = Variant::of(a)?;
    if let Some(n) = &a.build {
        return Ok(base.join(n));
    }
    let found: Vec<PathBuf> = fs::read_dir(&base)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.join(FILE).is_file() && variant.owns(p))
                .collect()
        })
        .unwrap_or_default();
    match found.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err("fw: there is no build to watch: run `fw build` first.".to_owned()),
        _ => Err(
            "fw: there is more than one build: say which with --build NAME, or with --wiring FILE."
                .to_owned(),
        ),
    }
}

/// Runs `fw watch`. `dev` is the folder of the port names. Returns the exit code.
pub fn watch(
    a: &Args,
    exe_dir: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
    dev: &Path,
    say: &mut Say,
) -> R<i32> {
    let w = Where {
        project: &a.project,
        exe_dir,
        env,
    };
    let project = std::path::absolute(&a.project).map_err(|e| format!("fw: project: {e}"))?;
    let dir = build_dir(a, &project);
    let arduino = match &dir {
        Ok(d) => d.to_string_lossy().ends_with("-arduino"),
        Err(_) => is_arduino(a, &project),
    };
    if arduino {
        return Err(NO_WATCH.to_owned());
    }
    let idf = Idf::from(&find(IDF_NEEDS, &a.flags, &w)?)?;
    let out = match dir {
        Ok(o) => o,
        Err(e) if a.dry_run => {
            say.line(format!("({e} The command below uses a placeholder.)"));
            project.join("build/BOARD-FRAMEWORK")
        }
        Err(e) => return Err(e),
    };
    let ports = match &a.port {
        Some(p) => vec![p.clone()],
        None => candidates(dev),
    };
    let port = match ports.as_slice() {
        [one] => one.clone(),
        _ if a.dry_run => "PORT".to_owned(),
        [] => return Err("fw: no serial port was found for the board. Plug it in, or pass --port PORT. (fw flash prints the checklist.)".to_owned()),
        many => return Err(format!("fw: more than one port could be the board: {}. fw never guesses. Pass --port PORT.", many.join(", "))),
    };
    let call = idf.idf_py(
        IdfVerb::Monitor,
        &project.join(crate::build_idf::ENTRY),
        &out,
        &port,
    );
    say.line(format!(
        "fw watch: the console of the board is shown by:\n  $ {}",
        call.show()
    ));
    if a.dry_run {
        return Ok(0);
    }
    if !out.join(FILE).is_file() {
        return Err(format!(
            "fw: `{}` is missing: run `fw build` first.",
            out.join(FILE).display()
        ));
    }
    call.exec().map_err(|e| match e.contains(PACKAGE) {
        true => format!(
            "fw: the console cannot be shown, because the Python package esp-idf-monitor (`{PACKAGE}`) is missing from ESP-IDF's Python `{}`; use any serial terminal instead, such as `screen PORT 115200`, on the port of the board's console (UART0 for a build with transports: [usb], whose USB socket carries Link).",
            idf.python.display()
        ),
        false => e,
    })?;
    Ok(0)
}

/// Runs `fw watch` with the real device folder.
pub fn run(a: &Args, exe_dir: Option<&Path>, env: &dyn Fn(&str) -> Option<String>) -> R<i32> {
    watch(a, exe_dir, env, Path::new("/dev"), &mut Say::new(true))
}
