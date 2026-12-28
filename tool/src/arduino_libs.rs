//! Finds the Arduino libraries that firmware.yaml lists under `libraries:`: in
//! the project, in the core, in the folder of --arduino-libraries. fw never
//! downloads or installs one; a missing one is an error that says how to get it.

use crate::fsx::R;
use std::fs;
use std::path::{Path, PathBuf};

/// One library that was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// Its name.
    pub name: String,
    /// The folder to copy, or None for a library of the core, which arduino-cli finds itself.
    pub copy: Option<PathBuf>,
}

/// The names of the folders in `dir`.
fn folders(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

/// True when the folder holds what Arduino takes for a library: library.properties, or a header at the top or in src/.
fn is_library(dir: &Path) -> bool {
    let header = |d: PathBuf| {
        fs::read_dir(d)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .any(|e| crate::arduino_tree::ends(&e.path(), &["h", "hpp"]))
    };
    dir.join("library.properties").is_file() || header(dir.to_path_buf()) || header(dir.join("src"))
}

/// Finds one library, or says where fw looked and how a person gets it.
fn one(name: &str, project: &Path, core: &Path, extra: Option<&Path>) -> R<Found> {
    let mut places = vec![
        (project.join("libraries"), true),
        (core.join("libraries"), false),
    ];
    places.extend(extra.map(|e| (e.to_path_buf(), true)));
    let mut near = String::new();
    for (dir, copy) in &places {
        // The listing gives the real spelling: many disks answer to any capitals, but the compiler of another computer does not.
        let have = folders(dir);
        if have.iter().any(|h| h == name) {
            let at = dir.join(name);
            if !is_library(&at) {
                return Err(format!(
                    "fw: `{}` is no Arduino library: it has no library.properties and no header at the top or in src/.",
                    at.display()
                ));
            }
            return Ok(Found {
                name: name.to_owned(),
                copy: copy.then_some(at),
            });
        }
        if let Some(h) = have.iter().find(|h| h.eq_ignore_ascii_case(name)) {
            near = format!(" There is `{h}` in `{}`: write it that way.", dir.display());
        }
    }
    let looked: Vec<String> = places
        .iter()
        .map(|(d, _)| format!("`{}`", d.display()))
        .collect();
    Err(format!(
        "fw: the Arduino library `{name}` of firmware.yaml was not found.{near} fw looked in {}. fw does not download libraries. Get it from its author (or with the Library Manager of the Arduino IDE), and put its folder at `{}`, or name the folder that holds your libraries with --arduino-libraries or TPP_ARDUINO_LIBRARIES.",
        looked.join(", "),
        project.join("libraries").join(name).display()
    ))
}

/// Finds every library, in the order of the list. The error has one line for each that is missing.
pub fn find(names: &[String], project: &Path, core: &Path, extra: Option<&Path>) -> R<Vec<Found>> {
    let (mut found, mut errors) = (Vec::new(), Vec::new());
    for n in names {
        match one(n, project, core, extra) {
            Ok(f) => found.push(f),
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        Ok(found)
    } else {
        Err(errors.join("\n"))
    }
}
