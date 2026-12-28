//! The last look before the write of `fw flash`: would the data that the board has
//! stored be lost (its owner and settings, for a device made with fw)? It is in nvs. The save of stage 6 shows
//! where the board has it; a build with another table does not find it again.

use crate::arduino_image::Image;
use crate::buildinfo::BuildInfo;
use crate::call::Say;
use crate::flash::Fl;
use crate::flash_empty::Empty;
use crate::flash_steps::{Go, answer};
use crate::flash_way::Way;
use crate::fsx::{R, io};
use crate::partitions::{AT, LEN, Table, blank};
use std::fs;
use std::path::Path;

/// Whose the data is: true for a device of ours and for a board of a shop.
const WHOSE: &str = "On a device made with fw this is its owner and its settings; on another board it is what its program stored.";
/// The option that goes on although it is lost.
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
    let named = |p: &Path| p.ends_with("partition_table/partition-table.bin");
    let found = image.parts.iter().find(|(at, p)| *at == AT || named(p));
    let table = match found {
        Some((_, p)) => Table::parse(&io("read", p, fs::read(p))?, flash),
        None => Err(format!("it has none at {AT:#x}")),
    };
    Ok(Plan { table, parts })
}

/// Why the data stored in this flash would be lost; `None` when it stays or when there is none.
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
                "the partition table on the board cannot be read ({e}), so fw cannot tell where its data is"
            ));
        }
    };
    for n in board.nvs() {
        if blank(&flash[n.at as usize..n.end() as usize]) {
            continue;
        }
        let has = format!("the board has data in {}", n.text());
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

/// Looks into the save and stops when the stored data would be lost, unless the option was given and the question is answered with yes. Then it returns the part that empties the nvs of this build, with its file written.
pub fn check(fl: &Fl, info: &BuildInfo, backup: &Path, say: &mut Say) -> R<Go<Option<Empty>>> {
    let flash = io("read", backup, fs::read(backup))?;
    let plan = build_plan(fl, &info.name, &info.out, Some(flash.len() as u64))?;
    let Some(why) = loss(&flash, &plan) else {
        say.line("fw: what the board has stored (nvs) stays where this build looks for it, or there is nothing. nvs is not touched.");
        return Ok(Go::On(None));
    };
    let table = plan.table.map_err(|e| {
        format!(
            "fw: the partition table of this build cannot be read ({e}), so nothing was written."
        )
    })?;
    let empty = Empty::of(&table, &info.out);
    let mine = empty.as_ref().map_or_else(
        || "This build has no nvs, so none is emptied.".to_owned(),
        |e| format!("The write then also empties {} of this build.", e.text),
    );
    if !fl.a.lose {
        say.stop(format!(
            "fw: STOP, nothing was written: what this board has stored (nvs) will be lost.\n  Why: {why}.\n  {WHOSE}\n  To keep it: write a build that has nvs at the board's place. That is a build with the framework that is on the board now (esp-idf and arduino put it at different places), or one with a partition table of your own.\n  To give it up: run the same command again with {LOSE}. {mine} A device made with fw then has no owner and its default settings: claim it and set it again.\n  The save of the board is kept: {}",
            backup.display()
        ));
        return Ok(Go::Stop);
    }
    say.line(format!(
        "fw: {LOSE}: what this board has stored (nvs) will be lost: {why}.\n  {WHOSE}\n  {mine}"
    ));
    let question = match &empty {
        Some(e) => format!("Write, empty {} and lose that data? [y/N]", e.text),
        None => "Write, and lose that data? [y/N]".to_owned(),
    };
    let Go::On(()) = answer(fl, &question, say)? else {
        return Ok(Go::Stop);
    };
    empty.as_ref().map_or(Ok(()), Empty::make)?;
    Ok(Go::On(empty))
}

/// Says in the plan of `--dry-run` what the look is, and where this build has its nvs. Returns the part that would empty it, when the option is given.
pub fn dry(fl: &Fl, name: &str, out: &Path, say: &mut Say) -> Option<Empty> {
    say.line(format!("\n  then look into that file (no command): the partition table of the board at {AT:#x} says where its stored data is (nvs).\n  {WHOSE}\n  When this build has nvs at another place, or writes over that of the board, or the table cannot be read, the data will be lost:\n  a real run stops there and writes nothing, unless nvs is empty."));
    say.line(if fl.a.lose {
        format!("  {LOSE} is given: it goes on, asks once more (--yes answers), and empties the nvs of this build.")
    } else {
        format!("  Only {LOSE} goes on; it asks once more (--yes answers), and empties the nvs of this build.")
    });
    match build_plan(fl, name, out, None).and_then(|p| p.table) {
        Ok(t) => {
            let all: Vec<String> = t.nvs().map(|n| n.text()).collect();
            let all = if all.is_empty() {
                "no nvs".into()
            } else {
                all.join(", ")
            };
            say.line(format!("  This build has: {all}"));
            Empty::of(&t, out).filter(|_| fl.a.lose)
        }
        Err(e) => {
            say.line(format!(
                "  Where this build has it is known after `fw build` ({e})."
            ));
            None
        }
    }
}
