//! The partition table of an ESP32, read from its bytes: that of a build, and that
//! of the board from the save of its flash. It says where the owner and the
//! settings are (the partition nvs), so a doubt is an error and never a guess.

/// Where the table is in the flash.
pub const AT: u64 = 0x8000;
/// How many bytes the table has.
pub const LEN: usize = 0xC00;
/// The bytes of one row.
const ROW: usize = 32;

/// One partition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The type and the subtype.
    pub kind: (u8, u8),
    /// Where it starts.
    pub at: u64,
    /// How many bytes it has.
    pub size: u64,
    /// Its name.
    pub name: String,
}

/// The type and subtype of an application that is not updated over the air.
pub const FACTORY: (u8, u8) = (0, 0);
/// The type and subtype of the first application of two.
pub const OTA_0: (u8, u8) = (0, 0x10);
/// The type and subtype of the note that says which application starts.
pub const OTADATA: (u8, u8) = (1, 0);
/// The type and subtype of nvs, which holds the owner and the settings.
pub const NVS: (u8, u8) = (1, 2);

impl Entry {
    /// The first byte after it.
    pub fn end(&self) -> u64 {
        self.at + self.size
    }

    /// Its name and place, for a message.
    pub fn text(&self) -> String {
        format!("`{}` at {:#x} to {:#x}", self.name, self.at, self.end() - 1)
    }
}

/// The partitions, in the order of their places.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table(pub Vec<Entry>);

/// Reads a number of four bytes, the lowest first.
fn number(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |n, x| n << 8 | u64::from(*x))
}

/// True when every byte is 0xFF, as in a flash that was never written.
pub fn blank(b: &[u8]) -> bool {
    b.iter().all(|x| *x == 0xFF)
}

impl Table {
    /// Reads the table for a flash of this many bytes. The checksum row must have its form; its value is not computed.
    pub fn parse(bytes: &[u8], flash: u64) -> Result<Table, String> {
        let bytes = bytes.get(..LEN).ok_or("it is too short")?;
        let mut rows: Vec<Entry> = Vec::new();
        let mut at = 0;
        for r in bytes.as_chunks::<ROW>().0 {
            if blank(r) || r.starts_with(&[0xEB, 0xEB]) {
                break;
            }
            if !r.starts_with(&[0xAA, 0x50]) {
                return Err(format!("row {} is not a partition", rows.len() + 1));
            }
            let name: Vec<u8> = r[12..28].iter().copied().take_while(|c| *c != 0).collect();
            rows.push(Entry {
                kind: (r[2], r[3]),
                at: number(&r[4..8]),
                size: number(&r[8..12]),
                name: String::from_utf8_lossy(&name).escape_debug().to_string(),
            });
            at += ROW;
        }
        let rest = &bytes[at..];
        let sum = rest.starts_with(&[0xEB, 0xEB]) && blank(&rest[2..16]);
        if !blank(&rest[if sum { ROW } else { 0 }..]) {
            return Err("there is something after its last row".into());
        }
        rows.sort_by_key(|e| e.at);
        if rows.is_empty() {
            return Err("it has no partition".into());
        }
        if let Some(e) = rows.iter().find(|e| e.size == 0 || e.end() > flash) {
            return Err(format!("`{}` does not fit into the flash", e.name));
        }
        if let Some(w) = rows.windows(2).find(|w| w[0].end() > w[1].at) {
            return Err(format!("`{}` reaches into `{}`", w[0].name, w[1].name));
        }
        Ok(Table(rows))
    }

    /// The first partition of a type and subtype.
    pub fn first(&self, kind: (u8, u8)) -> Option<&Entry> {
        self.0.iter().find(|e| e.kind == kind)
    }

    /// Every partition that is an nvs.
    pub fn nvs(&self) -> impl Iterator<Item = &Entry> {
        self.0.iter().filter(|e| e.kind == NVS)
    }
}
