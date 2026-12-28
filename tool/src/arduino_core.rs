//! The Arduino core of the build: the one that is installed in Arduino's data
//! folder (the package esp32:esp32), or an unpacked one that a flag names, with
//! its prebuilt ESP-IDF, its compiler and its esptool.

use crate::find::Tools;
use crate::fsx::{R, io};
use std::fs;
use std::path::{Path, PathBuf};

/// The version of the core that this fw was built with.
pub const TRIED: &str = "4.0.0";

/// The tools that take the place of the installed ones: the flag, and the property of the core that names its folder.
const OVERRIDES: &[(&str, &str)] = &[
    ("arduino-core-libs", "runtime.tools.esp32s3-libs.path"),
    ("arduino-compiler", "runtime.tools.esp-x32.path"),
    ("arduino-esptool", "runtime.tools.esptool_py.path"),
];

/// The core, found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Core {
    /// Its folder.
    pub path: PathBuf,
    /// Its version, from platform.txt.
    pub version: String,
    /// True for an unpacked core: it is reached by a link in the sketchbook.
    pub given: bool,
    /// The properties that name the unpacked tools.
    pub properties: Vec<String>,
}

/// The one version folder of an installed package, if it is there.
pub fn installed(dir: &Path) -> Option<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    v.sort();
    v.pop()
}

impl Core {
    /// Finds the core. Nothing is installed: a missing one is an error that says how a person gets it.
    pub fn locate(t: &Tools) -> R<Core> {
        let given = t.get("arduino-core");
        if given.is_some() {
            let missing: Vec<String> = OVERRIDES
                .iter()
                .filter(|(id, _)| t.get(id).is_none())
                .map(|(id, _)| format!("--{id}"))
                .collect();
            if !missing.is_empty() {
                return Err(format!(
                    "fw: --arduino-core names an unpacked core, which has no tools of its own: {} must be given too.",
                    missing.join(" and ")
                ));
            }
        }
        let data = t.need("arduino-data")?;
        let path = match given {
            Some(p) => p.to_path_buf(),
            None => installed(&data.join("packages/esp32/hardware/esp32"))
                .filter(|p| p.join("platform.txt").is_file())
                .ok_or(format!(
                    "fw: the Arduino core for the ESP32 is not installed in `{}`. fw does not install it. In the Arduino IDE open the Boards Manager and install \"esp32\" by Espressif, version {TRIED}. Or name an unpacked core with --arduino-core.",
                    data.display()
                ))?,
        };
        let file = path.join("platform.txt");
        let text = io("read", &file, fs::read_to_string(&file))?;
        let version = text
            .lines()
            .find_map(|l| l.strip_prefix("version="))
            .unwrap_or("unknown")
            .trim()
            .to_owned();
        let properties = OVERRIDES
            .iter()
            .filter_map(|(id, key)| Some(format!("{key}={}", t.get(id)?.display())))
            .collect();
        Ok(Core {
            path,
            version,
            given: given.is_some(),
            properties,
        })
    }

    /// The board's full name for arduino-cli. An unpacked core sits in the sketchbook's hardware/espressif/esp32.
    pub fn fqbn(&self) -> &'static str {
        if self.given {
            "espressif:esp32:esp32s3"
        } else {
            "esp32:esp32:esp32s3"
        }
    }

    /// Makes `hardware/espressif/esp32` of the build folder a link to the unpacked core, or removes the link when the installed core is used. Returns true when it changed.
    pub fn link(&self, out: &Path) -> R<bool> {
        let dir = out.join("hardware/espressif");
        let at = dir.join("esp32");
        let want = self.given.then_some(&self.path);
        let now = fs::symlink_metadata(&at).ok();
        if now.as_ref().is_some_and(|m| !m.is_symlink()) {
            return Err(format!(
                "fw: `{}` is a real file or folder; fw puts a link there. Move it away.",
                at.display()
            ));
        }
        if fs::read_link(&at).ok().as_ref() == want {
            return Ok(false);
        }
        for d in [out.join("hardware"), dir.clone()] {
            if fs::symlink_metadata(&d).is_ok_and(|m| m.is_symlink()) {
                return Err(format!("fw: `{}` is a link. Remove it.", d.display()));
            }
        }
        if now.is_some() {
            io("remove the link", &at, fs::remove_file(&at))?;
        }
        if let Some(core) = want {
            io("make the folder", &dir, fs::create_dir_all(&dir))?;
            io("make the link", &at, std::os::unix::fs::symlink(core, &at))?;
        }
        Ok(true)
    }
}
