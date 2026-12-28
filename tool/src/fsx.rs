//! Small file helpers: copy a tree, list a tree, compare two trees. Every
//! error says which path failed.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Result with a message that names the path.
pub type R<T> = Result<T, String>;

/// Wraps an I/O error with the path and the action.
pub fn io<T>(what: &str, p: &Path, r: std::io::Result<T>) -> R<T> {
    r.map_err(|e| format!("fw: cannot {what} `{}`: {e}", p.display()))
}

/// Writes a file as a new one beside its place and renames it over the old one, so another name of the old file (a hard link) keeps its text.
pub fn write_new(p: &Path, bytes: &[u8]) -> R<()> {
    let name = p.file_name().unwrap_or_default().to_string_lossy();
    let new = p.with_file_name(format!(".{name}.fw-new"));
    if fs::symlink_metadata(&new).is_ok() {
        io("remove", &new, fs::remove_file(&new))?; // left by a run that was stopped
    }
    let made = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&new);
    io("write", &new, made.and_then(|mut f| f.write_all(bytes)))?;
    io("write", p, fs::rename(&new, p))
}

/// Lists every file below root, as paths relative to it, sorted. A missing root is an empty list.
pub fn files(root: &Path) -> R<BTreeSet<PathBuf>> {
    let mut out = BTreeSet::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        if !dir.is_dir() {
            continue;
        }
        for e in io("read the folder", &dir, fs::read_dir(&dir))? {
            let p = io("read an entry of", &dir, e)?.path();
            if p.is_dir() {
                todo.push(p);
            } else if let Ok(rel) = p.strip_prefix(root) {
                out.insert(rel.to_path_buf());
            }
        }
    }
    Ok(out)
}

/// Copies every file below from into to, making the folders.
pub fn copy_tree(from: &Path, to: &Path) -> R<()> {
    for rel in files(from)? {
        let dest = to.join(&rel);
        if let Some(parent) = dest.parent() {
            io("make the folder", parent, fs::create_dir_all(parent))?;
        }
        io("copy to", &dest, fs::copy(from.join(&rel), &dest))?;
    }
    Ok(())
}

/// Compares the tree want (what the generators made) with have (the project's)
/// and returns one line for each file that is missing, extra or different.
/// prefix is written before each path in the lines.
pub fn diff(want: &Path, have: &Path, prefix: &str) -> R<Vec<String>> {
    let (w, h) = (files(want)?, files(have)?);
    let mut out = Vec::new();
    for rel in w.union(&h) {
        let name = format!("{prefix}{}", rel.display());
        match (w.contains(rel), h.contains(rel)) {
            (true, false) => out.push(format!("{name}: missing (fw generate writes it)")),
            (false, true) => out.push(format!("{name}: extra (fw generate would delete it)")),
            _ => {
                let a = io("read", &want.join(rel), fs::read(want.join(rel)))?;
                let b = io("read", &have.join(rel), fs::read(have.join(rel)))?;
                if a != b {
                    out.push(format!("{name}: differs"));
                }
            }
        }
    }
    Ok(out)
}

/// A folder that is removed when the value is dropped.
pub struct Scratch(pub PathBuf);

impl Drop for Scratch {
    /// Removes the folder; a failure is ignored (it is only scratch space).
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
