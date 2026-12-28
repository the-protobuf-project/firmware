//! `fw flash --dry-run`: every command fw would run, in order, with the reason.
//! It runs nothing that touches the board. The one program it ran is
//! `esptool version` (no port), to spell the commands for the version found.

use crate::call::{Call, Say};
use crate::esptool::Verb;
use crate::find::{Where, find};
use crate::flash::Fl;
use crate::flash_text::NO_BOARD;
use crate::flash_way::NO_WATCH;
use crate::flash_write::image_call;
use crate::fsx::R;
use crate::generate::wiring;
use crate::ports::candidates;
use crate::variant::Variant;
use std::path::Path;

/// Prints one call: the line, why, where, and whether it would touch the board.
fn show(c: &Call, say: &mut Say) {
    say.line(format!("  $ {}", c.show()));
    say.line(format!("      why: {}", c.why));
    say.line(format!("      in:  {}", c.cwd.display()));
    if !c.env.is_empty() {
        let names: Vec<&str> = c.env.iter().map(|(k, _)| k.as_str()).collect();
        say.line(format!("      env: {}", names.join(" ")));
    }
    let mark = if c.board {
        "touches the board: NOT RUN by --dry-run"
    } else {
        "does not touch the board"
    };
    say.line(format!("      [{mark}]"));
}

/// Prints the plan of the whole command. Returns 0, or 1 when firmware.yaml is refused (a real run stops there too).
pub fn plan(
    fl: &Fl,
    exe_dir: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
    say: &mut Say,
) -> R<i32> {
    let a = fl.a;
    let w = Where {
        project: &a.project,
        exe_dir,
        env,
    };
    let variant = Variant::of(a)?;
    let runtime = find(&["runtime"], &a.flags, &w)?;
    let wiring = match wiring(a, runtime.get("runtime")) {
        Ok(w) => w,
        Err(findings) => {
            say.stop(format!(
                "{findings}\nfw: {} is refused; a real run stops here, so the plan stops here.",
                variant.file()
            ));
            return Ok(1);
        }
    };
    let (board, framework) = (&wiring.build.board.value, &wiring.build.framework.value);
    if board != "esp32s3" || !["esp-idf", "arduino"].contains(&framework.as_str()) {
        return Err(format!(
            "fw: fw flash writes the board esp32s3 with esp-idf or arduino only (this project: {board}, {framework})."
        ));
    }
    say.line("fw flash --dry-run: every command, in order, with the reason. None that touches the board is run.");
    say.line(format!(
        "The one program run to make this plan: {} (no port is opened).",
        fl.et.version_call().show()
    ));
    say.line(format!("\nstage 1 of 10, the build, with the image. First the check that gen/ and link.lock are current:\n  $ fw generate --check --project {}{}\n      [reads only; not run by --dry-run]", a.project.display(), variant.flag()));
    let out = fl
        .project
        .join("build")
        .join(variant.build(board, framework));
    variant.check(framework)?;
    crate::build::real(&fl.project, &out)?;
    for c in fl.way.build_calls(&fl.project, &wiring.name, &out, a)? {
        show(&c, say);
    }
    let ports = match &a.port {
        Some(p) => vec![p.clone()],
        None => candidates(&fl.h.dev),
    };
    say.line(format!(
        "\nstage 2 and 3 of 10, find the board and read the chip. Candidate ports now: {}",
        if ports.is_empty() {
            "none".to_owned()
        } else {
            ports.join(", ")
        }
    ));
    if ports.is_empty() {
        say.line(format!("A real run would stop here and say:\n{NO_BOARD}"));
    }
    let to_try = if ports.is_empty() {
        vec!["PORT".to_owned()]
    } else {
        ports.clone()
    };
    for p in &to_try {
        show(
            &fl.et
                .call(Verb::FlashId, p, "ask the chip and the flash size", &[]),
            say,
        );
    }
    let port = if ports.len() == 1 {
        ports[0].clone()
    } else {
        "PORT".to_owned()
    };
    say.line("\nstage 4 of 10, security: stop when secure boot or flash encryption is on.");
    show(
        &fl.et.call(
            Verb::GetSecurityInfo,
            &port,
            "ask whether secure boot or flash encryption is on",
            &[],
        ),
        say,
    );
    say.line("\nstage 5 of 10, compare chip and flash size with the build, show both, ask \"Write? [y/N]\".\n  A different chip or flash size stops with no way on. --yes answers the question, never the comparison.");
    say.line("\nstage 6 of 10, save the whole flash to build/backup/MAC-DATE.bin (mode 0600), then check its size:");
    let rest = [
        "0".to_owned(),
        "FLASH_SIZE_FROM_STAGE_3".to_owned(),
        "build/backup/MAC-DATE.bin".to_owned(),
    ];
    show(
        &fl.et.call(
            Verb::ReadFlash,
            &port,
            "save the whole flash before the write",
            &rest,
        ),
        say,
    );
    let empty = crate::flash_keep::dry(fl, &wiring.name, &out, say);
    say.line("\nstage 7 of 10, write the image:");
    if let Some(e) = &empty {
        say.line(e.plan());
    }
    match image_call(fl, &wiring.name, &out, &port, empty.as_ref()) {
        Ok(c) => show(&c, say),
        Err(e) => say.line(format!("  one esptool write, with the files and their addresses from flash_args of the build. They cannot be shown now: run `fw build` first to see them here (for ESP-IDF with --image).\n  ({e})")),
    }
    say.line("\nstage 8 of 10, restart: esptool resets the chip when the write ends. No separate command.");
    match fl.way.monitor(&fl.project, &out, &port) {
        Some(c) => {
            say.line(format!(
                "stage 9 of 10, watch: run `fw watch --project {}{} --port {port}`, which runs:",
                a.project.display(),
                variant.flag()
            ));
            show(&c, say);
        }
        None => say.line(format!("stage 9 of 10, watch:\n  {NO_WATCH}")),
    }
    say.line("\nstage 10 of 10, report: one line with what was written and the backup file.");
    Ok(0)
}
