//! The last look before the write of `fw flash`: would the owner and the settings
//! on the board be lost? They are in the partition nvs. The save of stage 6 shows
//! where the board has it; a build with another table does not find it again.

use crate::arduino_image::Image;
use crate::buildinfo::BuildInfo;
use crate::call::Say;
use crate::flash::Fl;
use crate::flash_steps::{Go, answer};
use crate::flash_way::Way;
use crate::fsx::{R, io};
use crate::partitions::{AT, LEN, Table, blank};
use std::fs;
use std::path::Path;

/// The option that goes on although they are lost.
pub const LOSE: &str = "--lose-owner-and-settings";
/// The size of a sector: a write clears whole ones.
const SECTOR: u64 = 0x1000;

/// What a build writes: its partition table, and each part with its place (start, end) and name.
pub struct Plan {
    /// The table, or why there is none.
    pub table: Result<Table, String>,
    /// The parts.
    pub parts: Vec<(u64, u64, String)>,
}

/// Reads what the build in `out` writes to a flash of this size (`None`: the size that the build names).
pub fn build_plan(fl: &Fl, name: &str, out: &Path, flash: Option<u64>) -> R<Plan> {
    let image = match &fl.way {
        Way::Idf(..) => Image::open(out)?,
        Way::Arduino(_) => Image::read(&out.join("out"), name)?,
    };
    let mut parts = Vec::new();
    for (at, p) in &image.parts {
        let len = io("read", p, fs::metadata(p))?.len();
        let shown = p.file_name().unwrap_or_default().to_string_lossy();
        parts.push((*at, at + len.next_multiple_of(SECTOR), shown.into_owned()));
    }
    let flash = flash.or(image.flash()).unwrap_or(u64::from(u32::MAX));
    let table = match image.parts.iter().find(|(at, _)| *at == AT) {
        Some((_, p)) => Table::parse(&io("read", p, fs::read(p))?, flash),
        None => Err(format!("it has none at {AT:#x}")),
    };
    Ok(Plan { table, parts })
}

/// Why the owner and the settings in this flash would be lost; `None` when they stay or when there are none.
pub fn loss(flash: &[u8], plan: &Plan) -> Option<String> {
    if blank(flash) {
        return None;
    }
    let at = AT as usize;
    let bytes = flash.get(at..at + LEN).unwrap_or_default();
    let board = match Table::parse(bytes, flash.len() as u64) {
        Ok(t) => t,
        Err(e) => {
            return Some(format!(
                "the partition table on the board cannot be read ({e}), so fw cannot tell that they stay"
            ));
        }
    };
    for n in board.nvs() {
        if blank(&flash[n.at as usize..n.end() as usize]) {
            continue;
        }
        let has = format!("the board has them in {}", n.text());
        let table = match &plan.table {
            Ok(t) => t,
            Err(e) => {
                return Some(format!(
                    "{has}, and the partition table of this build cannot be read ({e})"
                ));
            }
        };
        if !table.nvs().any(|m| m == n) {
            let mine: Vec<String> = table.nvs().map(|m| m.text()).collect();
            return Some(if mine.is_empty() {
                format!("{has}, and this build has no such partition")
            } else {
                format!("{has}, and this build looks in {}", mine.join(" and "))
            });
        }
        if let Some((from, _, part)) = plan.parts.iter().find(|p| p.0 < n.end() && n.at < p.1) {
            return Some(format!(
                "{has}, and this build writes `{part}` at {from:#x} over it"
            ));
        }
    }
    None
}

/// Looks into the save and stops when the owner and the settings would be lost, unless the option was given and the question is answered with yes.
pub fn check(fl: &Fl, info: &BuildInfo, backup: &Path, say: &mut Say) -> R<Go<()>> {
    let flash = io("read", backup, fs::read(backup))?;
    let plan = build_plan(fl, &info.name, &info.out, Some(flash.len() as u64))?;
    let Some(why) = loss(&flash, &plan) else {
        say.line("fw: the owner and the settings on the board (nvs) stay where this build looks for them, or there are none.");
        return Ok(Go::On(()));
    };
    if !fl.a.lose {
        say.stop(format!(
            "fw: STOP, nothing was written: the owner and the settings on this board will be lost.\n  Why: {why}.\n  To keep them: write a build that has nvs at the board's place. That is a build with the framework that is on the board now (esp-idf and arduino put it at different places), or one with a partition table of your own.\n  To give them up: run the same command again with {LOSE}. The board then has no owner and starts with its default settings: claim it and set it again.\n  The save of the board is kept: {}",
            backup.display()
        ));
        return Ok(Go::Stop);
    }
    say.line(format!(
        "fw: {LOSE}: the owner and the settings on this board will be lost: {why}."
    ));
    answer(fl, "Write, and lose them? [y/N]", say)
}

/// Says in the plan of `--dry-run` what the look is, and where this build has its nvs.
pub fn dry(fl: &Fl, name: &str, out: &Path, say: &mut Say) {
    say.line(format!("\n  then look into that file (no command): the partition table of the board at {AT:#x} says where the owner and the settings are (nvs).\n  When this build has nvs at another place, or writes over that of the board, or the table cannot be read, they will be lost:\n  a real run stops there and writes nothing, unless nvs is empty."));
    say.line(if fl.a.lose {
        format!("  {LOSE} is given: it goes on, and asks \"Write, and lose them? [y/N]\" (--yes answers).")
    } else {
        format!("  Only {LOSE} goes on, and then it asks once more (--yes answers).")
    });
    let mine = build_plan(fl, name, out, None).and_then(|p| p.table);
    say.line(match mine {
        Ok(t) => {
            let all: Vec<String> = t.nvs().map(|n| n.text()).collect();
            format!(
                "  This build has: {}",
                if all.is_empty() {
                    "no nvs".into()
                } else {
                    all.join(", ")
                }
            )
        }
        Err(e) => format!("  Where this build has it is known after `fw build` ({e})."),
    });
}
