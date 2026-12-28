//! `fw key new`: makes the key of a device with encryption. The key is 32 bytes
//! from the operating system's generator, written as 64 hex digits into
//! `link-key.local` of the project, which only its owner may read and which git
//! must not see. The key is never printed, and an old one is never replaced.

use crate::args::Args;
use crate::call::Say;
use crate::fsx::{R, io};
use std::fmt::Write as _;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// The file of the project that holds the key.
pub const FILE: &str = "link-key.local";

/// The operating system's generator.
const RANDOM: &str = "/dev/urandom";

/// True when a line of .gitignore covers the key file of its folder.
fn covers(line: &str) -> bool {
    ["link-key.local", "/link-key.local", "*.local", "/*.local"].contains(&line.trim())
}

/// Makes .gitignore of the project cover the key file; says true when it had to add the line.
fn ignore(project: &Path) -> R<bool> {
    let path = project.join(".gitignore");
    let old = match fs::read_to_string(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => String::new(),
        r => io("read", &path, r)?,
    };
    // A later line that starts with ! could take the file back: then only our own line at the end is sure.
    let sure = old.lines().any(covers) && !old.lines().any(|l| l.trim().starts_with('!'));
    if sure || old.lines().last().is_some_and(covers) {
        return Ok(false);
    }
    let gap = if old.is_empty() || old.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let new = format!("{old}{gap}# The key of the device (fw key new): a secret.\n{FILE}\n");
    io("write", &path, fs::write(&path, new))?;
    Ok(true)
}

/// Writes the new key file. It is made with its rights, so nobody else can read it even for a moment.
fn write(path: &Path) -> R<()> {
    let mut key = [0u8; 32];
    let source = Path::new(RANDOM);
    let mut random = io("open", source, fs::File::open(source))?;
    io("read", source, random.read_exact(&mut key))?;
    let mut text = String::with_capacity(65);
    for b in key {
        let _ = write!(text, "{b:02x}");
    }
    text.push('\n');
    let file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path);
    let mut file = match file {
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            return Err(format!(
                "fw: `{}` is there already, and fw never replaces a key: the device and every phone that has it would no longer fit. Move the file away yourself if you want a new one.",
                path.display()
            ));
        }
        r => io("make", path, r)?,
    };
    io("write", path, file.write_all(text.as_bytes()))
}

/// Runs `fw key new`. Returns the exit code.
pub fn new(a: &Args) -> R<i32> {
    if !a.project.join("firmware.yaml").is_file() {
        return Err(format!(
            "fw: `{}` is no project: it has no firmware.yaml. Name one with --project DIR.",
            a.project.display()
        ));
    }
    let added = ignore(&a.project)?;
    let path = a.project.join(FILE);
    write(&path)?;
    forget(&a.project, None)?; // what was built with an older key: PlatformIO does not see that the key is another one
    if added {
        println!("fw: added {FILE} to .gitignore.");
    }
    println!(
        "fw: wrote a new key into {}. It is not shown here. Give the file to the phone or computer that may use the device, on a way that you trust, and use the same key_id there. One key for one device: do not build a second device with it.",
        path.display()
    );
    Ok(0)
}

/// The file of a build folder that holds the key (firmware/crypto/encryption.cmake of runtime-cpp writes it). Where it is, objects and images hold the key too.
const IN_BUILD: &str = "link_key.c";

/// Removes the build folders of the project that hold a key: `out`, and in a project with config/ every one of fw and of PlatformIO. They are only output. Returns those removed.
fn forget(project: &Path, out: Option<&Path>) -> R<Vec<PathBuf>> {
    let mut found: Vec<PathBuf> = out.map(Path::to_path_buf).into_iter().collect();
    if crate::layout::has_config(project) {
        for dir in ["build", ".pio/build"].map(|d| project.join(d)) {
            if fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
                let all = io("read", &dir, fs::read_dir(&dir))?;
                found.extend(all.flatten().map(|e| e.path()));
            }
        }
    }
    found.sort();
    found.dedup();
    found.retain(|d| {
        fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()) && d.join(IN_BUILD).is_file()
    });
    for dir in &found {
        io("remove", dir, fs::remove_dir_all(dir))?;
    }
    Ok(found)
}

/// Before a build into `out`: with encryption there must be a key; without it no build folder may still hold one from before.
pub fn ready(project: &Path, out: &Path, encrypted: bool, say: &mut Say) -> R<()> {
    check(project, encrypted)?;
    if !encrypted {
        for dir in forget(project, Some(out))? {
            say.line(format!(
                "fw: encryption is off now, so `{}` was removed: it held the key.",
                dir.display()
            ));
        }
    }
    Ok(())
}

/// Refuses a build with encryption and no key, before anything is built.
fn check(project: &Path, encrypted: bool) -> R<()> {
    if !encrypted || project.join(FILE).is_file() {
        return Ok(());
    }
    Err(format!(
        "fw: encryption is on, and there is no key: `{}` is missing. Make one with `fw key new --project {}`.",
        project.join(FILE).display(),
        project.display()
    ))
}
