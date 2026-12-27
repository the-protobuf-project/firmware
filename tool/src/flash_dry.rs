//! `fw flash --dry-run`: every command fw would run, in order, with the reason.
//! It runs nothing that touches the board. The one program it ran is
//! `esptool version` (no port), to spell the commands for the version found.

use crate::build_idf::{ENTRY, defaults, entry};
use crate::call::{Call, Say};
use crate::esptool::Verb;
use crate::find::{Where, find};
use crate::flash::Fl;
use crate::flash_text::NO_BOARD;
use crate::fsx::R;
use crate::generate::wiring;
use crate::idf_env::IdfVerb;
use crate::ports::candidates;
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
    let runtime = find(&["runtime"], &a.flags, &w)?;
    let wiring = match wiring(&a.project, a.release, runtime.get("runtime")) {
        Ok(w) => w,
        Err(findings) => {
            say.stop(format!("{findings}\nfw: firmware.yaml is refused; a real run stops here, so the plan stops here."));
            return Ok(1);
        }
    };
    let (board, framework) = (&wiring.build.board.value, &wiring.build.framework.value);
    if board != "esp32s3" || framework != "esp-idf" {
        return Err(format!(
            "fw: fw flash writes the board esp32s3 with esp-idf only (this project: {board}, {framework})."
        ));
    }
    say.line("fw flash --dry-run: every command, in order, with the reason. None that touches the board is run.");
    say.line(format!(
        "The one program run to make this plan: {} (no port is opened).",
        fl.et.version_call().show()
    ));
    say.line(format!("\nstage 1 of 10, the build, with the image. First the check that gen/ and link.lock are current:\n  $ fw generate --check --project {}\n      [reads only; not run by --dry-run]", a.project.display()));
    let out = fl
        .project
        .join("build")
        .join(format!("{board}-{framework}"));
    let e = entry(&fl.project).unwrap_or_else(|_| fl.project.join(ENTRY));
    show(
        &fl.idf
            .configure(&e, &out, &defaults(&e, a.release), &fl.defines),
        say,
    );
    show(&fl.idf.build(&e, &out, "all"), say);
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
    say.line("\nstage 7 of 10, write the image:");
    show(&fl.idf.idf_py(IdfVerb::Flash, &e, &out, &port), say);
    say.line("\nstage 8 of 10, restart: esptool resets the chip when the write ends. No separate command.");
    say.line(format!(
        "stage 9 of 10, watch: run `fw watch --project {} --port {port}`, which runs:",
        a.project.display()
    ));
    show(&fl.idf.idf_py(IdfVerb::Monitor, &e, &out, &port), say);
    say.line("\nstage 10 of 10, report: one line with what was written and the backup file.");
    Ok(0)
}
