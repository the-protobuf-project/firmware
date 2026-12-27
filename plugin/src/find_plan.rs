//! The one place that decides what phones look for: the advertisement bytes,
//! the scan response bytes and the names the apps search by. find_out.rs only
//! writes down what this file decides; find_tests.rs reads every written file
//! back and fails when two of them disagree.
//!
//! The 31 bytes of an advertisement: flags 3, one 128-bit service id 18, the
//! Fast Pair service data 7 (length, type 0x16, id 0xFE2C little-endian, the
//! 3-byte model id big-endian), 3 left. The name goes in the scan response.

use crate::model::{Find, Wiring};
use std::io::BufRead;
use std::path::Path;

/// Link's Bluetooth service id (embedded/link/docs/spec.md, 4.6), upper case with dashes.
pub const SERVICE_ID: &str = "E4112112-D52A-4AB3-9147-E635778DED59";

/// The most bytes that an advertisement or a scan response may hold.
pub const MAX_BYTES: usize = 31;

/// What the generator knows about how phones find the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The project name, the stem of the file names.
    pub project: String,
    /// The name phones see.
    pub name: String,
    /// True when the files for the iPhone app are written.
    pub apple: bool,
    /// True when the file for the Android app is written.
    pub android: bool,
    /// The Fast Pair model id, when the project has one.
    pub model_id: Option<[u8; 3]>,
    /// The advertisement, in parts: a short label and the bytes of each part.
    pub adv_parts: Vec<(&'static str, Vec<u8>)>,
    /// The scan response, in parts.
    pub rsp_parts: Vec<(&'static str, Vec<u8>)>,
}

impl Plan {
    /// Returns the bytes of the advertisement.
    pub fn adv(&self) -> Vec<u8> {
        self.adv_parts.iter().flat_map(|p| p.1.clone()).collect()
    }
    /// Returns the bytes of the scan response.
    pub fn scan_rsp(&self) -> Vec<u8> {
        self.rsp_parts.iter().flat_map(|p| p.1.clone()).collect()
    }
}

/// Returns the 16 bytes of the service id in the order an advertisement carries them (little-endian).
pub fn service_id_bytes() -> [u8; 16] {
    let hex: Vec<u8> = SERVICE_ID.bytes().filter(u8::is_ascii_hexdigit).collect();
    let mut out = [0u8; 16];
    for (i, pair) in hex.chunks(2).enumerate() {
        let text = std::str::from_utf8(pair).unwrap_or("00");
        out[15 - i] = u8::from_str_radix(text, 16).unwrap_or(0);
    }
    out
}

/// Reads the model id from the Fast Pair file. It reads only the line that
/// starts with `model_id`; every other line, the private key included, is never
/// parsed, copied or printed. The error names the file, never a line of it.
fn model_id(path: &Path) -> Result<[u8; 3], String> {
    let shown = path.display();
    let file = std::fs::File::open(path).map_err(|e| {
        format!("find.fast_pair: cannot read `{shown}`: {e}. Make the file (it is never committed; *.local is in .gitignore) with a line `model_id: 0xRRGGBB`, or take fast_pair out of firmware.yaml.")
    })?;
    for line in std::io::BufReader::new(file).lines() {
        let line = line.map_err(|_| format!("find.fast_pair: cannot read `{shown}` as text."))?;
        let Some(rest) = line.trim_start().strip_prefix("model_id") else {
            continue;
        };
        let value = rest.trim_start().strip_prefix(':').unwrap_or("").trim();
        let digits = value.strip_prefix("0x").unwrap_or(value);
        let bad = || {
            format!(
                "find.fast_pair: the model_id line of `{shown}` must be 6 hex digits such as 0xFA11ED."
            )
        };
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad());
        }
        let n = u32::from_str_radix(digits, 16).map_err(|_| bad())?;
        return Ok([(n >> 16) as u8, (n >> 8) as u8, n as u8]);
    }
    Err(format!(
        "find.fast_pair: `{shown}` has no model_id line. Write `model_id: 0xRRGGBB`."
    ))
}

/// Makes the plan, or says why not. None when firmware.yaml has no find: block.
/// wiring_path is firmware.yaml's path; the Fast Pair file is relative to its folder.
pub fn plan(w: &Wiring, wiring_path: &str) -> Result<Option<Plan>, String> {
    let Some(f) = &w.find else { return Ok(None) };
    let model = match &f.fast_pair {
        Some(rel) => {
            let dir = Path::new(wiring_path).parent().unwrap_or(Path::new(""));
            Some(model_id(&dir.join(&rel.value))?)
        }
        None => None,
    };
    Ok(Some(build(&w.name, f, model)))
}

/// Builds the plan from the block and the model id.
fn build(project: &str, f: &Find, model: Option<[u8; 3]>) -> Plan {
    let mut adv_parts = vec![(
        "flags: general discoverable, no classic",
        vec![0x02, 0x01, 0x06],
    )];
    let mut id = vec![0x11, 0x07];
    id.extend(service_id_bytes());
    adv_parts.push(("complete list of one 128-bit service id", id));
    if let Some(m) = model {
        adv_parts.push((
            "Fast Pair service data: service 0xFE2C, model id",
            vec![0x06, 0x16, 0x2C, 0xFE, m[0], m[1], m[2]],
        ));
    }
    let name = f.name.value.as_bytes();
    let mut rsp = vec![name.len() as u8 + 1, 0x09];
    rsp.extend(name);
    Plan {
        project: project.into(),
        name: f.name.value.clone(),
        apple: f.apple,
        android: f.android,
        model_id: model,
        adv_parts,
        rsp_parts: vec![("complete local name", rsp)],
    }
}
