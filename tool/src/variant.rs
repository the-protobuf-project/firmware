//! `--wiring firmware.NAME.yaml`: a second firmware file of the same project, for
//! another build of the same application, such as another transport.
//!
//! It shares everything but the build: `gen/` stays the one of `firmware.yaml`,
//! and only the files that a firmware file decides, `gen/firmware`, have a folder
//! of their own, `gen-NAME/firmware`. The build is `build/BOARD-FRAMEWORK-NAME`,
//! with `esp-idf/sdkconfig.NAME` after `sdkconfig.defaults`.

use crate::args::Args;
use crate::fsx::{R, copy_tree, diff, files, io};
use std::fs;
use std::path::{Path, PathBuf};

/// The firmware file of a project when the command names none.
const MAIN: &str = "firmware.yaml";

/// Which firmware file of the project a command is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    /// The NAME of firmware.NAME.yaml; None for firmware.yaml.
    name: Option<String>,
}

impl Variant {
    /// Reads `--wiring`: the name of a file in the project folder, never a path.
    pub fn of(a: &Args) -> R<Variant> {
        let Some(file) = a.flags.get("wiring").filter(|f| *f != MAIN) else {
            return Ok(Variant { name: None });
        };
        let name = file
            .strip_prefix("firmware.")
            .and_then(|f| f.strip_suffix(".yaml"))
            .filter(|n| {
                n.starts_with(|c: char| c.is_ascii_lowercase())
                    && n.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            });
        match name {
            Some(n) => Ok(Variant {
                name: Some(n.to_owned()),
            }),
            None => Err(format!(
                "fw: --wiring takes firmware.yaml or firmware.NAME.yaml in the project folder, with NAME in small letters, digits and -, not `{file}`."
            )),
        }
    }

    /// The name of the firmware file.
    pub fn file(&self) -> String {
        match &self.name {
            Some(n) => format!("firmware.{n}.yaml"),
            None => MAIN.to_owned(),
        }
    }

    /// The path of the firmware file, as messages show it.
    pub fn shown(&self, project: &Path) -> String {
        let p = project.join(self.file()).display().to_string();
        p.trim_start_matches("./").to_owned()
    }

    /// The name of the build, and of its folder below build/.
    pub fn build(&self, board: &str, framework: &str) -> String {
        match &self.name {
            Some(n) => format!("{board}-{framework}-{n}"),
            None => format!("{board}-{framework}"),
        }
    }

    /// True when a build folder can be this firmware file's; firmware.yaml, the default, does not choose.
    pub fn owns(&self, folder: &Path) -> bool {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        self.name
            .as_ref()
            .is_none_or(|n| name.ends_with(&format!("-{n}")))
    }

    /// The folder of the project with this variant's own generated files; None for firmware.yaml, whose files are all in gen/.
    pub fn own_gen(&self) -> Option<String> {
        self.name.as_ref().map(|n| format!("gen-{n}"))
    }

    /// The words to add to a command that is for this firmware file.
    pub fn flag(&self) -> String {
        match &self.name {
            Some(_) => format!(" --wiring {}", self.file()),
            None => String::new(),
        }
    }

    /// The files of sdkconfig defaults of the entry, in the order they are passed; those that are there.
    /// A NAME of two words, such as bluetooth-encrypted, takes sdkconfig.bluetooth first and then its own.
    pub fn defaults(&self, entry: &Path, release: bool) -> Vec<PathBuf> {
        let name = self.name.as_deref().unwrap_or_default();
        let words = name.match_indices('-').map(|(at, _)| &name[..at]);
        let own = words.chain((!name.is_empty()).then_some(name));
        ["defaults"]
            .into_iter()
            .chain(own)
            .chain(release.then_some("release"))
            .map(|f| entry.join(format!("sdkconfig.{f}")))
            .filter(|p| p.is_file())
            .collect()
    }

    /// Adds what the project's own entry must know: the folder with this variant's generated files.
    pub fn define(&self, defines: &mut Vec<String>) {
        if let Some(dir) = self.own_gen() {
            defines.push(format!("-DTPP_FW_GEN={dir}"));
        }
    }

    /// Refuses to change link.lock for a second firmware file: the table of ids belongs to all of them.
    pub fn lock(&self, update: bool) -> R<()> {
        if self.name.is_some() && update {
            return Err("fw: link.lock is shared: run `fw generate --update-lock` without --wiring, then `fw generate` with it.".into());
        }
        Ok(())
    }

    /// The end of `fw generate` for a second firmware file: what was made outside gen/firmware must be what gen/ has,
    /// and gen/firmware goes into the folder `own` (or, with `check`, is compared with it). Returns the exit code.
    pub fn settle(&self, stage: &Path, project: &Path, own: &str, check: bool) -> R<i32> {
        const PART: &str = "firmware";
        let (made, mine) = (stage.join("gen"), stage.join("own"));
        io("make the folder", &mine, fs::create_dir_all(&mine))?;
        let from = made.join(PART);
        io("move", &from, fs::rename(&from, mine.join(PART)))?;
        let mut stale = diff(&made, &project.join("gen"), "gen/")?;
        stale.retain(|l| !l.starts_with("gen/firmware/"));
        if !stale.is_empty() {
            stale.iter().for_each(|l| eprintln!("{l}"));
            eprintln!(
                "fw: gen/ does not fit {0}. Run `fw generate` first. If that does not help, {0} says more than another build:, wiring: or find:, and those are all it may change.",
                self.file()
            );
            return Ok(1);
        }
        let have = project.join(own);
        if check {
            let old = diff(&mine, &have, &format!("{own}/"))?;
            old.iter().for_each(|l| eprintln!("{l}"));
            println!(
                "fw: {own}/: {} file(s) not current.{}",
                old.len(),
                if old.is_empty() {
                    String::new()
                } else {
                    format!(" Run `fw generate{}`.", self.flag())
                }
            );
            return Ok(i32::from(!old.is_empty()));
        }
        if have.is_dir() {
            io("remove", &have, fs::remove_dir_all(&have))?;
        }
        copy_tree(&mine, &have)?;
        println!("fw: wrote {} files into {own}/.", files(&have)?.len());
        Ok(0)
    }

    /// Refuses a second firmware file for a framework whose build does not know it.
    pub fn check(&self, framework: &str) -> R<()> {
        if self.name.is_none() || framework == "esp-idf" {
            return Ok(());
        }
        Err(format!(
            "fw: {} says framework: {framework}; a second firmware file works with esp-idf only.",
            self.file()
        ))
    }
}
