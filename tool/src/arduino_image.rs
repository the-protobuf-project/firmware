//! The image that an Arduino build leaves: `flash_args` of the core names each
//! file with its address. fw reads it strictly, because it says where to write.

use crate::buildinfo::parse_size;
use crate::fsx::{R, io};
use std::fs;
use std::path::{Path, PathBuf};

/// The size of a sector: every address is a multiple of it.
const SECTOR: u64 = 0x1000;

/// The parts of the image, and how the flash chip is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    /// The flash mode (`dio`).
    pub mode: String,
    /// The flash frequency (`80m`).
    pub freq: String,
    /// The flash size (`4MB`).
    pub size: String,
    /// Each address with its file, in the order of the addresses.
    pub parts: Vec<(u64, PathBuf)>,
}

/// Reads one word of an option: letters and digits only.
fn word(v: Option<&str>) -> Option<String> {
    v.filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(str::to_owned)
}

/// Reads the text: the three options, then pairs of an address and a file of the same folder.
fn parse(text: &str, dir: &Path) -> Option<Image> {
    let (mut mode, mut freq, mut size) = (None, None, None);
    let mut parts = Vec::new();
    let mut words = text.split_whitespace();
    while let Some(w) = words.next() {
        match w.replace('_', "-").as_str() {
            "--flash-mode" => mode = Some(word(words.next())?),
            "--flash-freq" => freq = Some(word(words.next())?),
            "--flash-size" => size = Some(word(words.next())?),
            _ => {
                let at = u64::from_str_radix(w.strip_prefix("0x")?, 16).ok()?;
                let file = words
                    .next()
                    .filter(|f| !f.contains(['/', '\\']) && !f.starts_with(['.', '-']))?;
                parts.push((at, dir.join(file)));
            }
        }
    }
    parts.sort();
    Some(Image {
        mode: mode?,
        freq: freq?,
        size: size?,
        parts,
    })
}

impl Image {
    /// Reads `flash_args` of the build folder of arduino-cli and checks it: the four parts are there, they fit into the flash and none reaches into the next.
    pub fn read(dir: &Path, name: &str) -> R<Image> {
        let file = dir.join("flash_args");
        let text = io("read", &file, fs::read_to_string(&file))?;
        let bad = |why: &str| {
            format!(
                "fw: `{}`: {why}. Run `fw build` again; if it stays, this version of the Arduino core is not known to fw.",
                file.display()
            )
        };
        let image = parse(&text, dir).ok_or_else(|| bad("it is not understood"))?;
        for want in [
            format!("{name}.ino.bootloader.bin"),
            format!("{name}.ino.partitions.bin"),
            "boot_app0.bin".into(),
            format!("{name}.ino.bin"),
        ] {
            if !image.parts.iter().any(|(_, p)| *p == dir.join(&want)) {
                return Err(bad(&format!("`{want}` is not in it")));
            }
        }
        let end = parse_size(&image.size).ok_or_else(|| bad("the flash size is not known"))?;
        for (i, (at, p)) in image.parts.iter().enumerate() {
            let len = io("read", p, fs::metadata(p))?.len();
            let next = image.parts.get(i + 1).map_or(end, |n| n.0);
            if at % SECTOR != 0 || at.checked_add(len).is_none_or(|e| e > next) {
                return Err(bad(&format!("`{}` does not fit at {at:#x}", p.display())));
            }
        }
        Ok(image)
    }
}
