//! Stages 2 to 5 of `fw flash`: find the board, read the chip, check security,
//! compare and show. Nothing is written to the board in any of them.

use crate::backup;
use crate::buildinfo::BuildInfo;
use crate::call::Say;
use crate::esptool::Verb;
use crate::flash::Fl;
use crate::flash_text::{NO_BOARD, SECRET, table};
use crate::flash_way::Way;
use crate::fsx::R;
use crate::ports::candidates;
use crate::probe::{Probe, Security, parse_mac, parse_probe, parse_security};
use crate::said::reason;
use std::path::PathBuf;

/// A stage that may stop the command.
pub enum Go<T> {
    /// Go on with this.
    On(T),
    /// Stop: the exit code (the reason was said).
    Stop,
}

/// The first line of an error and its reason, for a port that did not answer.
fn brief(e: &str) -> String {
    match (e.lines().next().unwrap_or_default(), reason(e)) {
        (first, why) if first == why => first.to_owned(),
        (first, why) => format!("{first} | {why}"),
    }
}

/// Stages 2 and 3: the one board and what it is. None or two boards stop.
pub fn find_board(fl: &Fl, say: &mut Say) -> R<Go<Probe>> {
    say.line("fw flash, stage 2 and 3 of 10: find the board and read the chip");
    let ports = match &fl.a.port {
        Some(p) => vec![p.clone()],
        None => candidates(&fl.h.dev),
    };
    let mut found = Vec::new();
    for p in &ports {
        let call = fl
            .et
            .call(Verb::FlashId, p, "ask the chip and the flash size", &[]);
        match call.exec().map(|d| parse_probe(p, &d.stdout)) {
            Ok(Ok(mut b)) => {
                if b.mac.is_none() && !b.secure_download {
                    let mac = fl.et.call(
                        Verb::ReadMac,
                        p,
                        "read the MAC, which names the backup",
                        &[],
                    );
                    b.mac = mac.exec().ok().and_then(|d| parse_mac(&d.stdout));
                }
                found.push(b);
            }
            Ok(Err(e)) | Err(e) => {
                say.line(format!("{p}: no Espressif board answered ({})", brief(&e)))
            }
        }
    }
    match found.len() {
        0 => {
            say.stop(NO_BOARD);
            if !ports.is_empty() {
                say.stop(format!("(ports tried: {})", ports.join(", ")));
            }
            Ok(Go::Stop)
        }
        1 => Ok(Go::On(found.remove(0))),
        _ => {
            let list: Vec<&str> = found.iter().map(|b| b.port.as_str()).collect();
            say.stop(format!(
                "fw: more than one board answered: {}. fw never guesses between boards. Run again with --port PORT.",
                list.join(", ")
            ));
            Ok(Go::Stop)
        }
    }
}

/// Stage 4: secure boot or flash encryption on, or an answer that is not understood, stops.
pub fn security(fl: &Fl, b: &Probe, say: &mut Say) -> R<Go<Security>> {
    say.line(
        "fw flash, stage 4 of 10: security (fw never changes secure boot or flash encryption)",
    );
    if b.secure_download {
        say.stop("fw: the chip is in Secure Download Mode: its flash cannot be read, so fw stops.");
        return Ok(Go::Stop);
    }
    let call = fl.et.call(
        Verb::GetSecurityInfo,
        &b.port,
        "ask whether secure boot or flash encryption is on",
        &[],
    );
    let out = call.exec()?;
    match parse_security(&out.stdout) {
        Ok(s) if !s.secure_boot && !s.flash_encryption => Ok(Go::On(s)),
        Ok(s) => {
            let on = [
                (s.secure_boot, "secure boot"),
                (s.flash_encryption, "flash encryption"),
            ];
            let names: Vec<&str> = on.iter().filter(|(x, _)| *x).map(|(_, n)| *n).collect();
            say.stop(format!(
                "fw: {} is on in this chip. fw never writes over it and never changes it. Stopped.",
                names.join(" and ")
            ));
            Ok(Go::Stop)
        }
        Err(e) => {
            say.stop(format!("fw: esptool's security answer is not understood ({e}). An answer that is not known is a stop, never a yes."));
            Ok(Go::Stop)
        }
    }
}

/// Stage 5: shows board and build side by side. A different chip or flash size stops with no way on. Then asks.
/// Returns the file of the save that stage 6 will make.
pub fn compare(
    fl: &Fl,
    b: &Probe,
    s: &Security,
    info: &BuildInfo,
    say: &mut Say,
) -> R<Go<PathBuf>> {
    say.line("fw flash, stage 5 of 10: compare and show");
    let file = backup::path(
        &fl.project,
        b.mac.as_deref().unwrap_or("board"),
        (fl.h.now)(),
    );
    let shown = file
        .strip_prefix(&fl.project)
        .unwrap_or(&file)
        .display()
        .to_string();
    table(b, s, info, &shown).iter().for_each(|l| say.line(l));
    if b.chip != info.chip {
        say.stop(format!("fw: the chip is {} but the build is for {}. fw does not write a build to another chip. There is no option to go on.", b.chip, info.chip));
        return Ok(Go::Stop);
    }
    if b.flash_size != Some(info.flash_size) {
        let board = b.flash_text.as_deref().unwrap_or("not detected");
        let how = match &fl.way {
            Way::Idf(..) => "CONFIG_ESPTOOLPY_FLASHSIZE",
            Way::Arduino(_) => "such as --arduino-options FlashSize=8M",
        };
        say.stop(format!("fw: the board's flash is {board} but the build expects {} bytes. fw does not write a build to another flash size. There is no option to go on. Set the build's flash size to the board's ({how}) and build again.", info.flash_size));
        return Ok(Go::Stop);
    }
    say.line(SECRET);
    Ok(match answer(fl, "Write? [y/N]", say)? {
        Go::On(()) => Go::On(file),
        Go::Stop => Go::Stop,
    })
}

/// Asks a question before the write. `--yes` answers it; no terminal is a stop.
pub fn answer(fl: &Fl, question: &str, say: &mut Say) -> R<Go<()>> {
    if fl.a.yes {
        say.line(format!("{question} yes (--yes)"));
        return Ok(Go::On(()));
    }
    match (fl.h.confirm)(&format!("{question} ")) {
        Some(true) => Ok(Go::On(())),
        Some(false) => {
            say.stop("fw: not written (you did not answer yes). The board is as it was.");
            Ok(Go::Stop)
        }
        None => {
            say.stop("fw: there is no terminal to ask on, and --yes was not given. Not written.");
            Ok(Go::Stop)
        }
    }
}
