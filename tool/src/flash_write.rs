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

/// The calls of stage 7: ESP-IDF's own `idf.py flash`, or esptool with the parts that the Arduino build lists in flash_args.
/// `empty` is one more part for Arduino, and for ESP-IDF one write of esptool just before; the chip then stays in its boot loader, so the old program does not run in between.
pub fn image_calls(
    fl: &Fl,
    name: &str,
    out: &Path,
    port: &str,
    empty: Option<&Empty>,
) -> R<Vec<Call>> {
    let (word, dash) = if fl.et.major >= 5 {
        ("write-flash", '-')
    } else {
        ("write_flash", '_')
    };
    let part = |at: u64, file: &Path| [format!("{at:#x}"), file.display().to_string()];
    if let Way::Idf(idf, _) = &fl.way {
        let entry = fl.project.join(crate::build_idf::ENTRY);
        let first = empty.map(|e| {
            let mut args = vec!["--after".into(), format!("no{dash}reset"), word.to_owned()];
            args.extend(part(e.at, &e.file));
            fl.et
                .image("empty the nvs of this build", "esp32s3", port, args)
        });
        let image = idf.idf_py(IdfVerb::Flash, &entry, out, port);
        return Ok(first.into_iter().chain([image]).collect());
    }
    let mut i = crate::arduino_image::Image::read(&out.join("out"), name)?;
    i.parts.extend(empty.map(|e| (e.at, e.file.clone())));
    i.parts.sort();
    let mut args = vec![word.to_owned()];
    for (k, v) in [("mode", &i.mode), ("freq", &i.freq), ("size", &i.size)] {
        args.extend([format!("--flash{dash}{k}"), v.clone()]);
    }
    for (at, file) in &i.parts {
        args.extend(part(*at, file));
    }
    let why = "write the parts of the image with esptool";
    Ok(vec![fl.et.image(why, "esp32s3", port, args)])
}

/// Stage 7: writes the image with the calls above. A failure says where the backup is and how to put it back.
pub fn write(
    fl: &Fl,
    info: &BuildInfo,
    b: &Probe,
    backup: &Path,
    empty: Option<&Empty>,
    say: &mut Say,
) -> R<()> {
    say.line("fw flash, stage 7 of 10: write the image");
    let calls = image_calls(fl, &info.name, &info.out, &b.port, empty)?;
    let done = calls.iter().try_for_each(|c| c.exec().map(|_| ()));
    done.map_err(|e| {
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
            "fw flash, stage 9 of 10: to watch the console run: fw watch{project} --port {}",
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
