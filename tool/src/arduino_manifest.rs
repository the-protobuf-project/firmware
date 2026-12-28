//! Reads the manifest of the Arduino build, `firmware/boards/BOARD/arduino/libraries.txt`
//! of runtime-cpp: which files make which Arduino library, and the flags, the
//! board options and the stack of the build. One item a line, fields separated
//! by spaces, no quoting. Every error names the file and the line.

use crate::arduino_lines::parse;
use crate::fsx::R;
use std::path::Path;

/// The manifest's place below the runtime-cpp checkout, for a board.
pub fn place(board: &str) -> String {
    format!("firmware/boards/{board}/arduino/libraries.txt")
}

/// The folder that the source of a copy is relative to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Root {
    /// The runtime-cpp checkout.
    Runtime,
    /// The nanopb folder.
    Nanopb,
}

/// One `copy` line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copy {
    /// The line in the manifest.
    pub line: usize,
    /// What `from` is relative to.
    pub root: Root,
    /// The file, or the folder when `ext` is set.
    pub from: String,
    /// The ending of the files to take (`c`), when the line ends in `/*.c`.
    pub ext: Option<String>,
    /// The file below the library's src/, or the folder when `ext` is set (empty: src/ itself).
    pub to: String,
}

/// One library of the manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    /// Its name, which is its folder.
    pub name: String,
    /// Its files.
    pub copies: Vec<Copy>,
}

/// The manifest, read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifest {
    /// The file, as the messages name it.
    pub file: String,
    /// The libraries, in the order of the file.
    pub libraries: Vec<Library>,
    /// The compiler flags of the whole build.
    pub flags: Vec<String>,
    /// The board options of the core, as `KEY=VALUE`.
    pub options: Vec<String>,
    /// The stack of the loop task in bytes, when the file says it.
    pub stack: Option<u32>,
}

impl Manifest {
    /// The error of a line.
    pub fn error(&self, line: usize, why: &str) -> String {
        format!("fw: {}:{line}: {why}", self.file)
    }
}

/// Reads the manifest of a board from the runtime-cpp checkout.
pub fn read(runtime: &Path, board: &str) -> R<Manifest> {
    let p = runtime.join(place(board));
    let text = std::fs::read_to_string(&p).map_err(|e| {
        format!(
            "fw: this runtime-cpp checkout has no Arduino build for {board}: cannot read `{}` ({e}). Take a newer runtime-cpp, or build with `framework: esp-idf`.",
            p.display()
        )
    })?;
    parse(&p.display().to_string(), &text)
}
