//! Plans the sketchbook of an Arduino build: the sketch NAME/ with the owner's
//! app/ and the generated headers, and libraries/ with the libraries of the
//! manifest, the messages of the project and the owner's libraries.

use crate::arduino_libs::Found;
use crate::arduino_manifest::Manifest;
use crate::arduino_ours::{finish, ours};
use crate::arduino_tree::{Tree, ends, list};
use crate::fsx::R;
use std::path::{Path, PathBuf};

/// The stack of the loop task when the manifest does not say it (the core's own default).
const STACK: u32 = 8192;

/// What the plan is made of.
pub struct Parts<'a> {
    /// The project folder.
    pub project: &'a Path,
    /// The project name.
    pub name: &'a str,
    /// True with `device_service: true`.
    pub device: bool,
    /// The runtime-cpp checkout.
    pub runtime: &'a Path,
    /// The nanopb folder.
    pub nanopb: &'a Path,
    /// The libraries of the owner.
    pub libraries: &'a [Found],
}

/// The text of build_opt.h: the core gives its lines to every compiler call.
pub fn build_opt(m: &Manifest) -> String {
    let stack = format!("-DTPP_FW_LOOP_STACK={}", m.stack.unwrap_or(STACK));
    let mut lines = m.flags.clone();
    lines.push(stack);
    lines.join("\n") + "\n"
}

/// Plans the sketch: the owner's app/, the generated headers and the entry.
fn sketch(t: &mut Tree, m: &Manifest, p: &Parts) -> R<()> {
    let dir = Path::new(p.name);
    t.add(
        dir.join("build_opt.h"),
        build_opt(m).into(),
        "fw (the flags of the build)",
    )?;
    let app = p.project.join("app");
    for f in list(&app)? {
        let deep = f.components().count() > 1 && !f.starts_with("src");
        if ends(&f, &["ino", "pde"]) {
            return Err(format!(
                "fw: `{}` is a sketch, but the sketch of this project is made by fw generate (gen/firmware/{}.ino). Put your code into app.hpp.",
                app.join(&f).display(),
                p.name
            ));
        }
        if deep && ends(&f, &["c", "cc", "cpp", "cxx", "S"]) {
            return Err(format!(
                "fw: `{}` would not be compiled: Arduino compiles the sources beside the sketch and those in its folder src/. Move it to app/ or to app/src/.",
                app.join(&f).display()
            ));
        }
        t.copy(&app.join(&f), dir.join(&f))?;
    }
    let firmware = p.project.join("gen/firmware");
    let entry = PathBuf::from(format!("{}.ino", p.name));
    for f in list(&firmware)? {
        if f == entry || ends(&f, &["h", "hpp"]) {
            t.copy(&firmware.join(&f), dir.join(&f))?;
        }
    }
    if t.has(&dir.join(&entry)) {
        return Ok(());
    }
    Err(format!(
        "fw: `{}` is missing. Run `fw generate`.",
        firmware.join(&entry).display()
    ))
}

/// Plans every file of the build.
pub fn plan(m: &Manifest, p: &Parts) -> R<Tree> {
    let mut t = Tree::default();
    sketch(&mut t, m, p)?;
    ours(&mut t, m, p)?;
    let messages = format!("{}_messages", p.name);
    let src = Path::new("libraries").join(&messages).join("src");
    for dir in ["gen/nanopb", "gen/link"] {
        let from = p.project.join(dir);
        for f in list(&from)? {
            if ends(&f, &["c", "h", "cpp", "hpp"]) {
                t.copy(&from.join(&f), src.join(&f))?;
            }
        }
    }
    finish(&mut t, &messages)?;
    for l in p.libraries {
        if let Some(from) = &l.copy {
            for f in list(from)? {
                t.copy(
                    &from.join(&f),
                    Path::new("libraries").join(&l.name).join(&f),
                )?;
            }
        }
    }
    Ok(t)
}
