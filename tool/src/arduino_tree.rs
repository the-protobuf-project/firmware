//! The files that fw lays out for an Arduino build, planned first and written
//! then: only a file that changed is written, a stale one is removed, and a link
//! that somebody put into the folder is taken away and never followed.

use crate::fsx::{R, io};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// One planned file.
struct Item {
    /// Its path below the build folder.
    path: PathBuf,
    /// Its text.
    bytes: Vec<u8>,
    /// Where it comes from, for the messages.
    from: String,
}

/// The planned files, by their path in small letters: a disk of a Mac or of Windows takes A.h and a.h for one file.
#[derive(Default)]
pub struct Tree(BTreeMap<String, Item>);

/// The key of a path.
fn key(p: &Path) -> String {
    p.to_string_lossy().to_ascii_lowercase()
}

impl Tree {
    /// Plans a file. When the place is taken, the error is where the file that has it comes from.
    pub fn add(&mut self, path: PathBuf, bytes: Vec<u8>, from: &str) -> Result<(), String> {
        if let Some(there) = self.0.get(&key(&path)) {
            return Err(there.from.clone());
        }
        let from = from.to_owned();
        self.0.insert(key(&path), Item { path, bytes, from });
        Ok(())
    }

    /// Plans a copy of a file, with a message of its own when the place is taken.
    pub fn copy(&mut self, from: &Path, to: PathBuf) -> R<()> {
        let bytes = io("read", from, fs::read(from))?;
        let name = to.display().to_string();
        self.add(to, bytes, &from.display().to_string()).map_err(|there| {
            format!(
                "fw: two files would be `{name}` of the Arduino build: `{there}` and `{}`. Rename one.",
                from.display()
            )
        })
    }

    /// True when a file is planned at this path.
    pub fn has(&self, path: &Path) -> bool {
        self.0.contains_key(&key(path))
    }

    /// True when a file of exactly this spelling is planned.
    fn exact(&self, path: &Path) -> bool {
        self.0.get(&key(path)).is_some_and(|i| i.path == path)
    }

    /// Makes the folders `managed` of `out` hold the planned files and nothing else. Returns how many files were written and removed.
    pub fn sync(&self, out: &Path, managed: &[&str]) -> R<(usize, usize)> {
        let (mut written, mut removed) = (0, 0);
        for m in managed {
            self.clean(out, Path::new(m), &mut removed)?;
        }
        for i in self.0.values() {
            let to = out.join(&i.path);
            if fs::read(&to).is_ok_and(|have| have == i.bytes) {
                continue;
            }
            if let Some(dir) = to.parent() {
                io("make the folder", dir, fs::create_dir_all(dir))?;
            }
            io("write", &to, fs::write(&to, &i.bytes))?;
            written += 1;
        }
        Ok((written, removed))
    }

    /// Removes what is not planned at and below `rel`. A link is removed itself; what it names is not touched.
    fn clean(&self, out: &Path, rel: &Path, removed: &mut usize) -> R<()> {
        let p = out.join(rel);
        let Ok(meta) = fs::symlink_metadata(&p) else {
            return Ok(());
        };
        if !meta.is_dir() {
            if meta.is_symlink() || !self.exact(rel) {
                io("remove", &p, fs::remove_file(&p))?;
                *removed += 1;
            }
            return Ok(());
        }
        for e in io("read the folder", &p, fs::read_dir(&p))? {
            let name = io("read an entry of", &p, e)?.file_name();
            self.clean(out, &rel.join(name), removed)?;
        }
        if io("read the folder", &p, fs::read_dir(&p))?
            .next()
            .is_none()
        {
            io("remove the folder", &p, fs::remove_dir(&p))?;
        }
        Ok(())
    }
}

/// Lists the files below `root`, sorted, relative to it. Names that start with a dot are left out. The root may be a link; a link inside is refused, because it could lead anywhere.
pub fn list(root: &Path) -> R<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut todo = vec![PathBuf::new()];
    while let Some(rel) = todo.pop() {
        let dir = root.join(&rel);
        for e in io("read the folder", &dir, fs::read_dir(&dir))? {
            let e = io("read an entry of", &dir, e)?;
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let kind = io("look at", &e.path(), e.file_type())?;
            let path = rel.join(e.file_name());
            if kind.is_symlink() {
                return Err(format!(
                    "fw: `{}` is a link. fw copies only real files into the Arduino build. Put the file itself there.",
                    e.path().display()
                ));
            }
            if kind.is_dir() {
                todo.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// True when the file has one of these endings.
pub fn ends(p: &Path, endings: &[&str]) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| endings.contains(&e))
}
