//! Plans the libraries of the manifest: the files of each `copy` line, and what
//! Arduino needs beside them.

use crate::arduino_layout::Parts;
use crate::arduino_manifest::{Copy, Manifest, Root};
use crate::arduino_tree::{Tree, ends};
use crate::fsx::{R, io};
use std::fs;
use std::path::{Path, PathBuf};

/// The library with the sources of the standard device service; it needs the project's own messages.
const DEVICE: &str = "tpp_device";

/// The text of library.properties for a library that fw lays out.
fn properties(name: &str) -> String {
    format!(
        "name={name}\nversion={}\nauthor=The Protobuf Project\nmaintainer=The Protobuf Project\nsentence=Laid out by fw build. Do not edit: the next build writes it again.\nparagraph=\ncategory=Communication\nurl=https://github.com/the-protobuf-project/firmware\narchitectures=esp32\nincludes={name}.h\n",
        env!("CARGO_PKG_VERSION")
    )
}

/// Adds what Arduino needs of every library of ours: its properties, and the header by which a sketch finds it.
pub fn finish(t: &mut Tree, name: &str) -> R<()> {
    let dir = Path::new("libraries").join(name);
    let by_fw = "fw";
    t.add(
        dir.join("library.properties"),
        properties(name).into(),
        by_fw,
    )?;
    let head = dir.join("src").join(format!("{name}.h"));
    if !t.has(&head) {
        let text = "// Written by fw build. A sketch includes this file, so that Arduino finds the library.\n#pragma once\n";
        t.add(head, text.into(), by_fw)?;
    }
    Ok(())
}

/// The files of one `copy` line, each with its place below src/. A file that a link takes out of the root is refused.
fn sources(m: &Manifest, c: &Copy, root: &Path) -> R<Vec<(PathBuf, PathBuf)>> {
    let from = root.join(&c.from);
    let pairs = match &c.ext {
        None if from.is_file() => vec![(from.clone(), PathBuf::from(&c.to))],
        None => Vec::new(),
        Some(ext) => {
            let mut v: Vec<PathBuf> = fs::read_dir(&from)
                .into_iter()
                .flatten()
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_file() && ends(p, &[ext]))
                .collect();
            v.sort();
            v.into_iter()
                .filter_map(|p| {
                    let to = Path::new(&c.to).join(p.file_name()?);
                    Some((p, to))
                })
                .collect()
        }
    };
    let star = c
        .ext
        .as_ref()
        .map(|e| format!("/*.{e}"))
        .unwrap_or_default();
    if pairs.is_empty() {
        return Err(m.error(
            c.line,
            &format!("there is no such file: `{}{star}`.", from.display()),
        ));
    }
    let real = io("find", root, fs::canonicalize(root))?;
    for (p, _) in &pairs {
        if !io("find", p, fs::canonicalize(p))?.starts_with(&real) {
            return Err(m.error(
                c.line,
                &format!("`{}` is a link out of its folder.", p.display()),
            ));
        }
    }
    Ok(pairs)
}

/// Plans the libraries of the manifest.
pub fn ours(t: &mut Tree, m: &Manifest, p: &Parts) -> R<()> {
    if p.device && !m.libraries.iter().any(|l| l.name == DEVICE) {
        return Err(format!(
            "fw: firmware.yaml has `device_service: true`, but `{}` has no library {DEVICE}. Take a newer runtime-cpp.",
            m.file
        ));
    }
    for l in m.libraries.iter().filter(|l| p.device || l.name != DEVICE) {
        for c in &l.copies {
            let root = match c.root {
                Root::Runtime => p.runtime,
                Root::Nanopb => p.nanopb,
            };
            for (from, to) in sources(m, c, root)? {
                let at = Path::new("libraries").join(&l.name).join("src").join(&to);
                let bytes = io("read", &from, fs::read(&from))?;
                t.add(at, bytes, &from.display().to_string())
                    .map_err(|there| {
                        m.error(
                            c.line,
                            &format!(
                                "two copies go to `{}` of {}; the first is `{there}`.",
                                to.display(),
                                l.name
                            ),
                        )
                    })?;
            }
        }
        finish(t, &l.name)?;
    }
    Ok(())
}
