//! The image that a build leaves: `flash_args` of ESP-IDF or of the Arduino core
//! names each file with its address. fw reads it strictly, because it says where to
//! write, and holds it against the partition table of the build.

use crate::buildinfo::parse_size;
use crate::fsx::{R, io};
use crate::partitions::{AT, Entry, FACTORY, OTA_0, OTADATA, Table};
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

/// The files of an image, by what they are, as one framework names them.
pub struct Names {
    /// The boot loader.
    pub boot: String,
    /// The partition table.
    pub table: String,
    /// The note that says which application starts.
    pub note: String,
    /// True when an image without the note is refused; else it is wanted only when the table has otadata.
    pub always: bool,
    /// The application.
    pub app: String,
    /// The partitions that the application may be in: the first of these that the table has.
    pub slots: [(u8, u8); 2],
}

/// The error of a file `flash_args`.
pub fn bad(dir: &Path, why: &str) -> String {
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

    /// Checks that each file is there and that none reaches into the next or out of the flash.
    fn fits(&self, dir: &Path, end: u64) -> R<()> {
        for (i, (at, p)) in self.parts.iter().enumerate() {
            let len = io("read", p, fs::metadata(p))?.len();
            let next = self.parts.get(i + 1).map_or(end, |n| n.0);
            if at % SECTOR != 0 || at.checked_add(len).is_none_or(|e| e > next) {
                return Err(bad(
                    dir,
                    &format!("`{}` does not fit at {at:#x}", p.display()),
                ));
            }
        }
        Ok(())
    }

    /// Checks the image: these files and nothing else, each at the place that the partition table of the build gives it, none too large.
    pub fn exact(self, dir: &Path, n: Names) -> R<Image> {
        let note = n.always.then_some(&n.note);
        for want in [Some(&n.boot), Some(&n.table), note, Some(&n.app)]
            .into_iter()
            .flatten()
        {
            if !self.parts.iter().any(|(_, p)| *p == dir.join(want)) {
                return Err(bad(dir, &format!("`{want}` is not in it")));
            }
        }
        let end = self
            .flash()
            .ok_or_else(|| bad(dir, "the flash size is not known"))?;
        self.fits(dir, end)?;
        let bytes = io("read", &dir.join(&n.table), fs::read(dir.join(&n.table)))?;
        let t = Table::parse(&bytes, end)
            .map_err(|e| bad(dir, &format!("its partition table `{}`: {e}", n.table)))?;
        if t.0[0].at < AT + SECTOR || bytes.len() as u64 > SECTOR {
            return Err(bad(dir, "a partition starts inside the partition table"));
        }
        let none = |what: &str| bad(dir, &format!("its partition table has no {what}"));
        let room = |e: &Entry| (e.at, e.size);
        let otadata = t.first(OTADATA).map(room);
        if n.always && otadata.is_none() {
            return Err(none("otadata (choose another PartitionScheme)"));
        }
        let app = n.slots.iter().find_map(|k| t.first(*k)).map(room);
        let app = app.ok_or_else(|| none("partition for the application"))?;
        let mut want = vec![(n.boot, (0, AT)), (n.table, (AT, SECTOR)), (n.app, app)];
        want.extend(otadata.map(|o| (n.note, o)));
        if self.parts.len() > want.len() {
            let many = if want.len() == 4 { "four" } else { "three" };
            let why = format!("it writes more than the {many} files of a build");
            return Err(bad(dir, &why));
        }
        for (file, (at, room)) in want {
            let p = dir.join(&file);
            if !self.parts.contains(&(at, p.clone())) {
                return Err(bad(dir, &format!("`{file}` is not at its place {at:#x}")));
            }
            let len = io("read", &p, fs::metadata(&p))?.len();
            if len > room {
                return Err(bad(
                    dir,
                    &format!("`{file}` has {len} bytes, and its place at {at:#x} has {room}"),
                ));
            }
        }
        Ok(self)
    }

    /// Reads and checks `flash_args` of the build folder of arduino-cli.
    pub fn read(dir: &Path, name: &str) -> R<Image> {
        Image::open(dir)?.exact(
            dir,
            Names {
                boot: format!("{name}.ino.bootloader.bin"),
                table: format!("{name}.ino.partitions.bin"),
                note: "boot_app0.bin".into(),
                always: true,
                app: format!("{name}.ino.bin"),
                slots: [OTA_0, FACTORY],
            },
        )
    }
}
