//! The serial ports that may hold a board. Only the NAMES in the device folder
//! are listed; no port is opened here.

use std::fs;
use std::path::Path;

/// The name starts that mark a serial port of a USB board, on a Mac and on Linux.
const STARTS: &[&str] = &[
    "cu.usb",
    "cu.wchusbserial",
    "cu.SLAB_USBtoUART",
    "ttyACM",
    "ttyUSB",
];

/// Lists the candidate ports in the device folder (`/dev`), sorted. A folder that cannot be read is an empty list.
pub fn candidates(dev: &Path) -> Vec<String> {
    let Ok(rd) = fs::read_dir(dev) else {
        return Vec::new();
    };
    let mut v: Vec<String> = rd
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| STARTS.iter().any(|s| n.starts_with(s)))
        .map(|n| dev.join(n).display().to_string())
        .collect();
    v.sort();
    v
}
