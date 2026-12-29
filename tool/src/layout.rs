//! The build files of a project with the folder config/: platformio.ini and the
//! CMake files. fw makes them like gen/, but some are outside of it, where an
//! owner could have a file of their own; so each carries a mark, and a file
//! without the mark is never overwritten.

use crate::fsx::{R, io};
use crate::template::{MARK, build_files};
use protoc_gen_firmware::config::FOLDER;
use protoc_gen_firmware::model::Wiring;
use std::fs;
use std::path::Path;

/// nanopb's run-time files: they are copied into gen/, so that a build needs no nanopb.
const NANOPB: &[&str] = &[
    "LICENSE.txt",
    "pb.h",
    "pb_common.c",
    "pb_common.h",
    "pb_decode.c",
    "pb_decode.h",
    "pb_encode.c",
    "pb_encode.h",
];

/// True when the project has the folder config/, so that fw writes its build files.
pub fn has_config(project: &Path) -> bool {
    project.join(FOLDER).is_dir()
}

/// The build files of one project.
pub struct Layout {
    /// Those outside gen/: the path in the project and the text.
    files: Vec<(String, String)>,
}

/// Writes one file and its folder.
fn put(path: &Path, text: &str) -> R<()> {
    if let Some(dir) = path.parent() {
        io("make the folder", dir, fs::create_dir_all(dir))?;
    }
    io("write", path, fs::write(path, text))
}

impl Layout {
    /// Makes the files. Those of gen/ go into the staging folder, beside what the plugins wrote; None for a project without config/.
    pub fn stage(w: &Wiring, stage: &Path, nanopb: &Path) -> R<Option<Layout>> {
        if w.config.is_none() {
            return Ok(None);
        }
        let (inside, files): (Vec<_>, Vec<_>) = build_files(w)
            .into_iter()
            .partition(|(path, _)| path.starts_with("gen/"));
        for (path, text) in inside {
            put(&stage.join(path), &text)?;
        }
        let to = stage.join("gen/build/nanopb");
        io("make the folder", &to, fs::create_dir_all(&to))?;
        for name in NANOPB {
            io(
                "copy",
                &nanopb.join(name),
                fs::copy(nanopb.join(name), to.join(name)),
            )?;
        }
        Ok(Some(Layout { files }))
    }

    /// Refuses when a file is there that fw did not write.
    pub fn refuse(&self, project: &Path) -> R<()> {
        for (path, _) in &self.files {
            let at = project.join(path);
            if at.is_file() && !io("read", &at, fs::read_to_string(&at))?.contains(MARK) {
                return Err(format!(
                    "fw: `{path}` is not from fw (it lacks the words \"{MARK}\"), and fw would write its own there. Nothing was written. Move your file away; the settings of the build are in config/."
                ));
            }
        }
        Ok(())
    }

    /// One line for each file that is missing or different.
    pub fn stale(&self, project: &Path) -> Vec<String> {
        let state = |(path, text): &(String, String)| match fs::read(project.join(path)) {
            Err(_) => Some(format!("{path}: missing (fw generate writes it)")),
            Ok(have) => (have != text.as_bytes()).then(|| format!("{path}: differs")),
        };
        self.files.iter().filter_map(state).collect()
    }

    /// Writes the files and returns how many.
    pub fn write(&self, project: &Path) -> R<usize> {
        for (path, text) in &self.files {
            put(&project.join(path), text)?;
        }
        Ok(self.files.len())
    }
}
