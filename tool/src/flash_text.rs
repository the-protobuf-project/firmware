//! The words of `fw flash`: the texts of the design (E.2) and the table that
//! shows the board and the build side by side.

use crate::buildinfo::{BuildInfo, size_text};
use crate::esptool::READ_BAUD;
use crate::probe::{Probe, Security};

/// What is printed when no board is found (the design's text, E.2).
pub const NO_BOARD: &str = "No ESP32 board was found on any serial port.
  1. Is the cable plugged into the board and the computer? Use a cable that carries data;
     a poor cable is a known cause of failures.
  2. Some boards have two USB sockets. Use the one the board's guide names for programming.
  3. Is another program holding the port (a serial monitor, another fw)? Close it.
  4. On Linux: is your user in the group dialout (or uucp)?
  5. Put the board in download mode by hand: hold BOOT, press and release RESET (EN),
     then let go of BOOT. Run fw flash again.
  6. The board may be asleep, or its firmware may use the USB pins: the USB port then
     disappears. Do stage 5.";

/// The line printed once about the save.
pub const SECRET: &str = "The backup is a clone of the device and a secret: it is mode 0600 and lives in build/, which must stay out of git.";

/// Says `on` or `off` the way the table does.
fn state(on: bool) -> &'static str {
    if on { "ENABLED" } else { "disabled" }
}

/// Seconds the save takes at the line rate (a floor: a byte is ten bits).
pub fn save_floor_secs(bytes: u64) -> u64 {
    bytes / (u64::from(READ_BAUD) / 10)
}

/// The table of the board and the build, one row for each fact (the layout of the design, E).
pub fn table(b: &Probe, s: &Security, info: &BuildInfo, save_to: &str) -> Vec<String> {
    let row = |k: &str, l: &str, r: &str| format!("{k:<20} {l:<42} {r}");
    let flash = b.flash_text.clone().unwrap_or_else(|| "unknown".into());
    let kind = if info.release {
        "release"
    } else {
        "development"
    };
    let mib = b.flash_size.unwrap_or(0) >> 20;
    vec![
        row("", "the board", "the build"),
        row("chip", &b.chip_text, &info.chip),
        row("flash", &flash, &size_text(info.flash_size)),
        row("secure boot", state(s.secure_boot), "(never changed)"),
        row(
            "flash encryption",
            state(s.flash_encryption),
            "(never changed)",
        ),
        row(
            "build",
            &format!("{kind}, {}", info.name),
            "(the image to write)",
        ),
        row(
            "save to",
            &format!(
                "{save_to}, {mib} MiB, about {} s at {READ_BAUD} baud",
                save_floor_secs(b.flash_size.unwrap_or(0))
            ),
            "",
        ),
        "chip and flash size can be compared; the board itself cannot be read.".to_owned(),
    ]
}
