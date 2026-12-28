//! The image that a build leaves: `flash_args` of ESP-IDF or of the Arduino core
//! names each file with its address. fw reads it strictly, because it says where to
//! write, and holds the one of Arduino against the partition table of the build.

use crate::buildinfo::parse_size;
use crate::fsx::{R, io};
use crate::partitions::{AT, FACTORY, OTA_0, OTADATA, Table};
use std::fs;
use std::path::{Component, Path, PathBuf};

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

/// True for a path that stays below the folder: plain names only.
fn below(f: &str) -> bool {
    !f.contains('\\')
        && !f.starts_with(['.', '-'])
        && Path::new(f)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
}

/// Reads the text: the three options, then pairs of an address and a file below the folder.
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
                let file = words.next().filter(|f| below(f))?;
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

/// The four files of an Arduino build: boot loader, partition table, the note of what starts, application.
fn four(name: &str) -> [String; 4] {
    [
        format!("{name}.ino.bootloader.bin"),
        format!("{name}.ino.partitions.bin"),
        "boot_app0.bin".into(),
        format!("{name}.ino.bin"),
    ]
}

/// The error of a file `flash_args`.
fn bad(dir: &Path, why: &str) -> String {
    format!(
        "fw: `{}`: {why}. Run `fw build` again; if it stays, fw does not know this image and does not write it.",
        dir.join("flash_args").display()
    )
}

impl Image {
    /// Reads `flash_args` of a build folder, with no check of the places.
    pub fn open(dir: &Path) -> R<Image> {
        let file = dir.join("flash_args");
        let text = io("read", &file, fs::read_to_string(&file))?;
        parse(&text, dir).ok_or_else(|| bad(dir, "it is not understood"))
    }

    /// The size of the flash that the image is for, when it names one.
    pub fn flash(&self) -> Option<u64> {
        parse_size(&self.size)
    }

    /// Checks that each of the four files is at the place that the partition table of the build gives it.
    fn places(&self, dir: &Path, name: &str, end: u64) -> R<()> {
        let [boot, table, note, app] = four(name);
        let bytes = io("read", &dir.join(&table), fs::read(dir.join(&table)))?;
        let t = Table::parse(&bytes, end)
            .map_err(|e| bad(dir, &format!("its partition table `{table}`: {e}")))?;
        if t.0[0].at < AT + SECTOR || bytes.len() as u64 > SECTOR {
            return Err(bad(dir, "a partition starts inside the partition table"));
        }
        let slot = |e: Option<&_>, what: &str| {
            let e: &crate::partitions::Entry =
                e.ok_or_else(|| bad(dir, &format!("its partition table has no {what}")))?;
            Ok::<_, String>((e.at, e.size))
        };
        let otadata = slot(t.first(OTADATA), "otadata (choose another PartitionScheme)")?;
        let program = slot(
            t.first(OTA_0).or(t.first(FACTORY)),
            "partition for the application",
        )?;
        let want = [
            (boot, (0, AT)),
            (table, (AT, SECTOR)),
            (note, otadata),
            (app, program),
        ];
        for (file, (at, room)) in want {
            let p = dir.join(&file);
            let len = io("read", &p, fs::metadata(&p))?.len();
            if !self.parts.contains(&(at, p)) {
                return Err(bad(dir, &format!("`{file}` is not at its place {at:#x}")));
            }
            if len > room {
                return Err(bad(
                    dir,
                    &format!("`{file}` has {len} bytes, and its place at {at:#x} has {room}"),
                ));
            }
        }
        Ok(())
    }

    /// Reads `flash_args` of the build folder of arduino-cli and checks it: the four parts and nothing else, each at its place, none reaching into the next.
    pub fn read(dir: &Path, name: &str) -> R<Image> {
        let image = Image::open(dir)?;
        for want in four(name) {
            if !image.parts.iter().any(|(_, p)| *p == dir.join(&want)) {
                return Err(bad(dir, &format!("`{want}` is not in it")));
            }
        }
        let end = image
            .flash()
            .ok_or_else(|| bad(dir, "the flash size is not known"))?;
        for (i, (at, p)) in image.parts.iter().enumerate() {
            let len = io("read", p, fs::metadata(p))?.len();
            let next = image.parts.get(i + 1).map_or(end, |n| n.0);
            if at % SECTOR != 0 || at.checked_add(len).is_none_or(|e| e > next) {
                return Err(bad(
                    dir,
                    &format!("`{}` does not fit at {at:#x}", p.display()),
                ));
            }
        }
        if image.parts.len() != 4 {
            return Err(bad(dir, "it writes more than the four files of a build"));
        }
        image.places(dir, name, end)?;
        Ok(image)
    }
}
