//! Stages 6 to 10 of `fw flash`: save the whole flash, write, restart, say how
//! to watch, report. The write is the one step that changes the board.

use crate::backup;
use crate::buildinfo::BuildInfo;
use crate::call::Say;
use crate::esptool::Verb;
use crate::flash::Fl;
use crate::fsx::R;
use crate::idf_env::IdfVerb;
use crate::probe::Probe;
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

/// Stage 7: writes the image with ESP-IDF's own `idf.py flash`. A failure says where the backup is and how to put it back.
pub fn write(fl: &Fl, info: &BuildInfo, b: &Probe, backup: &Path, say: &mut Say) -> R<()> {
    say.line("fw flash, stage 7 of 10: write the image");
    let entry = fl.project.join(crate::build_idf::ENTRY);
    let call = fl.idf.idf_py(IdfVerb::Flash, &entry, &info.out, &b.port);
    call.exec().map_err(|e| {
        let put_back = format!(
            "{} --port {} {} 0 {}",
            fl.et.program_name(),
            b.port,
            if fl.et.major >= 5 { "write-flash" } else { "write_flash" },
            backup.display()
        );
        format!(
            "{e}\nfw: the write failed. The board may hold a half-written image and may not start.\n  Your backup of the flash before the write: {}\n  To put the board back as it was, with the board in download mode, run:\n    {put_back}\n  fw has no restore command: a restore is a write that skips the comparison.",
            backup.display()
        )
    })?;
    Ok(())
}

/// Stages 8 to 10: the restart, how to watch, the report line.
pub fn tail(fl: &Fl, info: &BuildInfo, b: &Probe, backup: &Path, say: &mut Say) {
    say.line("fw flash, stage 8 of 10: restart. esptool resets the chip when the write ends, so the board starts the new image.");
    let project = if fl.a.project == Path::new(".") {
        String::new()
    } else {
        format!(" --project {}", fl.a.project.display())
    };
    say.line(format!(
        "fw flash, stage 9 of 10: to watch the console run: fw watch{project} --port {}",
        b.port
    ));
    say.line(format!(
        "fw flash, stage 10 of 10: wrote {} ({}, {}) to {} at {} UTC; the backup is {}.",
        info.name,
        info.chip,
        crate::buildinfo::size_text(info.flash_size),
        b.port,
        backup::stamp((fl.h.now)()),
        backup.display()
    ));
}
