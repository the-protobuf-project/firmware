//! The emptying of nvs: when a person gives up what a board has stored, the nvs of
//! the build is written full of 0xFF. What the board had there would else be read
//! as a half store: with the old owner still in it, or with no free page.

use crate::flash_keep::LOSE;
use crate::fsx::{R, write_new};
use crate::partitions::Table;
use std::path::{Path, PathBuf};

/// The file of 0xFF in the build folder.
const FILE: &str = "nvs-empty.bin";

/// The one part that empties nvs: its place, size and file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Empty {
    /// Where the nvs of the build starts.
    pub at: u64,
    /// How many bytes it has.
    pub size: u64,
    /// The file, exactly as long as the partition.
    pub file: PathBuf,
    /// Its name and place, for a message.
    pub text: String,
}

impl Empty {
    /// The part for the partition `nvs` of the table of the build (or its only nvs of another name); `None` when it has none.
    pub fn of(table: &Table, out: &Path) -> Option<Empty> {
        let n = table
            .nvs()
            .find(|n| n.name == "nvs")
            .or(table.nvs().next())?;
        Some(Empty {
            at: n.at,
            size: n.size,
            file: out.join(FILE),
            text: n.text(),
        })
    }

    /// Writes the file.
    pub fn make(&self) -> R<()> {
        let size = usize::try_from(self.size).map_err(|e| format!("fw: nvs: {e}"))?;
        write_new(&self.file, &vec![0xFF; size])
    }

    /// What the plan of `--dry-run` says about it, before the calls of the write.
    pub fn plan(&self) -> String {
        format!(
            "  With {LOSE}, only when the look found a difference and after your yes, {} is emptied: {} bytes of 0xFF from {}. The write is then the one shown; else that file is not in it.",
            self.text,
            self.size,
            self.file.display()
        )
    }
}
