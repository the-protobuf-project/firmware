//! Stages 6 to 10 of `fw flash`: save the whole flash, write, restart, say how
//! to watch, report. The write is the one step that changes the board.

use crate::backup;
use crate::buildinfo::BuildInfo;
use crate::call::Call;
use crate::call::Say;
use crate::esptool::Verb;
use crate::flash::Fl;
use crate::flash_empty::Empty;
use crate::flash_way::{NO_WATCH, Way};
use crate::fsx::R;
use crate::idf_image::CHIP;
use crate::probe::Probe;
use crate::run::Failed;
use crate::variant::Variant;
use std::path::{Path, PathBuf};

/// Stage 6: reads the whole flash into `file` (mode 0600) and checks its size. Any failure stops; nothing was written.
pub fn save(fl: &Fl, b: &Probe, file: &Path, say: &mut Say) -> R<PathBuf> {
    say.line("fw flash, stage 6 of 10: save the board's whole flash (nothing is written yet)");
    let size = b.flash_size.ok_or("fw: the flash size is not known.")?;
    backup::create(file)?;
    let rest = ["0".to_owned(), size.to_string(), file.display().to_string()];
    let call = fl.et.call(
        Verb::ReadFlash,
        &b.port,
        "save the whole flash before the write",
        &rest,
    );
    let left = format!(
        "The file that was started is left, so you can look at it: {}",
        file.display()
    );
    call.exec()
        .map_err(|e| format!("{e}\nfw: the save failed, so nothing was written. {left}"))?;
    backup::check_size(file, size)
        .map_err(|e| format!("fw: the save is short ({e}), so nothing was written. {left}"))?;
    say.line(format!("fw: saved {size} bytes to {}", file.display()));
    Ok(file.to_path_buf())
}

/// How esptool of this version spells the write.
fn write_word(fl: &Fl) -> &'static str {
    if fl.et.major >= 5 {
        "write-flash"
    } else {
        "write_flash"
    }
}

/// The call of stage 7, the one write: esptool with the options and the files that the build lists in flash_args. `empty` is one more part of it.
pub fn image_call(fl: &Fl, name: &str, out: &Path, port: &str, empty: Option<&Empty>) -> R<Call> {
    let mut i = fl.way.parts(name, out)?;
    i.parts.extend(empty.map(|e| (e.at, e.file.clone())));
    i.parts.sort();
    let dash = if fl.et.major >= 5 { '-' } else { '_' };
    let mut args = vec![write_word(fl).to_owned()];
    for (k, v) in [("mode", &i.mode), ("freq", &i.freq), ("size", &i.size)] {
        args.extend([format!("--flash{dash}{k}"), v.clone()]);
    }
    for (at, file) in &i.parts {
        args.extend([format!("{at:#x}"), file.display().to_string()]);
    }
    let why = "write the parts of the image with esptool";
    Ok(fl.et.image(why, CHIP, port, args))
}

/// What a failed write did to the flash. esptool 4 and 5 say "Writing" and "Flash will be ..." before they change the first byte, and what they said is complete when they end by themselves.
fn state(f: &Failed) -> &'static str {
    let announced = ["Writing", "Flash will be "]
        .iter()
        .any(|w| f.said.contains(w));
    // A shell script around esptool ends with 128 and more when esptool was stopped from outside.
    let by_itself = !f.started || f.code.is_some_and(|c| c < 128);
    if announced {
        "the write failed after it had begun. The board may hold a half-written image and may not start."
    } else if by_itself {
        "the write did not begin: esptool ended before it announced one, so the board should still hold what it held. When the cause is gone, run fw flash again; the backup below is for the case that the board does not start."
    } else {
        "the write failed, and fw cannot tell whether it had begun: esptool was stopped from outside. The board may hold a half-written image and may not start."
    }
}

/// Stage 7: writes the image with the call above. A failure says what the board may hold, where the backup is and how to put it back.
pub fn write(
    fl: &Fl,
    info: &BuildInfo,
    b: &Probe,
    backup: &Path,
    empty: Option<&Empty>,
    say: &mut Say,
) -> R<()> {
    say.line("fw flash, stage 7 of 10: write the image");
    let call = image_call(fl, &info.name, &info.out, &b.port, empty)?;
    call.exec_or_how().map_err(|f| {
        let put_back = format!(
            "{} --port {} {} 0 {}",
            fl.et.program_name(),
            b.port,
            write_word(fl),
            backup.display()
        );
        format!(
            "{}\nfw: {}\n  Your backup of the flash before the write: {}\n  To put the board back as it was, with the board in download mode, run:\n    {put_back}\n  fw has no restore command: a restore is a write that skips the comparison.",
            f.text,
            state(&f),
            backup.display()
        )
    })?;
    Ok(())
}

/// Stages 8 to 10: the restart, how to watch, the report line.
pub fn tail(
    fl: &Fl,
    info: &BuildInfo,
    b: &Probe,
    backup: &Path,
    empty: Option<&Empty>,
    say: &mut Say,
) {
    say.line("fw flash, stage 8 of 10: restart. esptool resets the chip when the write ends, so the board starts the new image.");
    let project = if fl.a.project == Path::new(".") {
        String::new()
    } else {
        format!(" --project {}", fl.a.project.display())
    };
    match &fl.way {
        Way::Idf(..) => say.line(format!(
            "fw flash, stage 9 of 10: to watch the console run: fw watch{project}{} --port {}",
            Variant::of(fl.a).map_or(String::new(), |v| v.flag()),
            b.port
        )),
        Way::Arduino(_) => say.line(format!("fw flash, stage 9 of 10: watch.\n{NO_WATCH}")),
    }
    say.line(format!(
        "fw flash, stage 10 of 10: wrote {} ({}, {}) to {} at {} UTC; the backup is {}.",
        info.name,
        info.chip,
        crate::buildinfo::size_text(info.flash_size),
        b.port,
        backup::stamp((fl.h.now)()),
        backup.display()
    ));
    if let Some(e) = empty {
        say.line(format!("fw: {} of this build was emptied. A device made with fw now has no owner and its default settings: claim it and set it again.", e.text));
    }
}
