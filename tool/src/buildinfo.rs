//! What a build leaves for `fw flash`: `fw-build.json` in the build folder (chip,
//! flash size, development or release), and the small readers of the text files
//! the framework writes (`sdkconfig`, `project_description.json`).

use crate::fsx::{R, io};
use std::fs;
use std::path::{Path, PathBuf};

/// The name of the file that records a build.
pub const FILE: &str = "fw-build.json";

/// What one build made, as `fw flash` needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildInfo {
    /// The project name (firmware.yaml).
    pub name: String,
    /// The board folder name (`esp32s3`).
    pub board: String,
    /// The framework (`esp-idf`).
    pub framework: String,
    /// The chip the image is built for (`esp32s3`).
    pub chip: String,
    /// The flash size the build expects, in bytes (0 when the build has none).
    pub flash_size: u64,
    /// True for a release build.
    pub release: bool,
    /// True when the flashable image was made too.
    pub image: bool,
    /// The build folder, `build/BOARD-FRAMEWORK/` of the project.
    pub out: PathBuf,
}

/// Returns the text after `"key":` in a flat JSON text, without quotes.
pub fn json_field(text: &str, key: &str) -> Option<String> {
    let at = text.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = text[at..].trim_start().strip_prefix(':')?.trim_start();
    let end = rest.find([',', '\n', '}']).unwrap_or(rest.len());
    Some(rest[..end].trim().trim_matches('"').to_owned())
}

/// Returns the value of `KEY="text"` or `KEY=value` in a sdkconfig text.
pub fn sdk_value(text: &str, key: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .map(|v| v.trim().trim_matches('"').to_owned())
}

/// Reads a size such as `8MB` or `256KB` into bytes.
pub fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let n = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit = match s[n.len()..].to_ascii_uppercase().as_str() {
        "KB" => 1 << 10,
        "MB" => 1 << 20,
        "GB" => 1 << 30,
        _ => return None,
    };
    n.parse::<u64>().ok().map(|n| n * unit)
}

/// Writes a size in bytes as `8MB` (or bytes when it is not a whole number of megabytes).
pub fn size_text(bytes: u64) -> String {
    match bytes {
        0 => "none".to_owned(),
        b if b % (1 << 20) == 0 => format!("{}MB", b >> 20),
        b => format!("{b} bytes"),
    }
}

impl BuildInfo {
    /// Writes `fw-build.json` into the build folder.
    pub fn write(&self) -> R<()> {
        let s = |k: &str, v: &str| format!("  \"{k}\": \"{v}\",\n");
        let text = format!(
            "{{\n  \"fw_build\": 1,\n{}{}{}{}  \"flash_size\": {},\n  \"release\": {},\n  \"image\": {}\n}}\n",
            s("name", &self.name),
            s("board", &self.board),
            s("framework", &self.framework),
            s("chip", &self.chip),
            self.flash_size,
            self.release,
            self.image
        );
        let p = self.out.join(FILE);
        io("write", &p, fs::write(&p, text))
    }

    /// Reads `fw-build.json` of a build folder. A missing or unreadable file says to run `fw build`.
    pub fn read(out: &Path) -> R<BuildInfo> {
        let p = out.join(FILE);
        let text = fs::read_to_string(&p).map_err(|e| {
            format!(
                "fw: cannot read `{}` ({e}). Run `fw build` first.",
                p.display()
            )
        })?;
        let f = |k: &str| {
            json_field(&text, k).ok_or(format!(
                "fw: `{}` has no \"{k}\". Run `fw build` again.",
                p.display()
            ))
        };
        Ok(BuildInfo {
            name: f("name")?,
            board: f("board")?,
            framework: f("framework")?,
            chip: f("chip")?,
            flash_size: f("flash_size")?
                .parse()
                .map_err(|_| format!("fw: `{}`: flash_size is not a number.", p.display()))?,
            release: f("release")? == "true",
            image: f("image")? == "true",
            out: out.to_path_buf(),
        })
    }
}
