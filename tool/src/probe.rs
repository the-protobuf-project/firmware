//! Reads what esptool prints (4.x and 5.x) into facts. The output of a vendor
//! program is text that nobody promised: anything that is not understood is an
//! error, and the command stops. It is never taken as a success.

use crate::buildinfo::parse_size;

/// What `flash_id` showed of one board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    /// The serial port.
    pub port: String,
    /// The chip as esptool describes it (`ESP32-S3 (QFN56) (revision v0.2)`).
    pub chip_text: String,
    /// The chip family in the build's spelling (`esp32s3`).
    pub chip: String,
    /// The flash size as esptool wrote it (`8MB`), if it was detected.
    pub flash_text: Option<String>,
    /// The flash size in bytes, if it was detected.
    pub flash_size: Option<u64>,
    /// The MAC address, lowercase, without colons, if esptool printed it.
    pub mac: Option<String>,
    /// True when the chip is in Secure Download Mode (flash cannot be read).
    pub secure_download: bool,
}

/// What `get_security_info` showed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Security {
    /// True when secure boot is on.
    pub secure_boot: bool,
    /// True when flash encryption is on.
    pub flash_encryption: bool,
}

/// Reads the MAC from a `MAC:` line (the answer of `read_mac`), lowercase, without colons.
pub fn parse_mac(out: &str) -> Option<String> {
    out.lines()
        .find_map(|l| l.trim().strip_prefix("MAC:"))
        .map(|m| m.trim().replace(':', "").to_ascii_lowercase())
}

/// The family of a chip description, as the build writes it: `ESP32-S3 (QFN56)` is `esp32s3`.
pub fn family(desc: &str) -> String {
    let word = desc.split([' ', '(']).next().unwrap_or("");
    let mut parts = word.split('-');
    let mut out = parts.next().unwrap_or("").to_ascii_lowercase();
    if let Some(p) = parts.next() {
        let mut c = p.chars();
        if let (Some(a), Some(b), None) = (c.next(), c.next(), c.next())
            && a.is_ascii_alphabetic()
            && b.is_ascii_digit()
        {
            out.push_str(&p.to_ascii_lowercase());
        }
    }
    out
}

/// Reads the answer of `flash_id` (the connect lines come with it).
pub fn parse_probe(port: &str, out: &str) -> Result<Probe, String> {
    let value = |prefixes: &[&str]| {
        out.lines().find_map(|l| {
            prefixes
                .iter()
                .find_map(|p| l.trim().strip_prefix(p))
                .map(|v| v.trim().to_owned())
        })
    };
    let chip_text = value(&["Chip is ", "Chip type:"])
        .ok_or("esptool did not say which chip it found (no \"Chip is\" or \"Chip type:\" line)")?;
    let flash_text = value(&["Detected flash size:"]);
    Ok(Probe {
        port: port.to_owned(),
        chip: family(&chip_text),
        flash_size: flash_text.as_deref().and_then(parse_size),
        flash_text,
        mac: parse_mac(out),
        secure_download: out.contains("Secure Download Mode"),
        chip_text,
    })
}

/// Reads the answer of `get_security_info`. A missing line is an error.
pub fn parse_security(out: &str) -> Result<Security, String> {
    let on = |key: &str| {
        out.lines()
            .find_map(|l| l.trim().strip_prefix(key))
            .map(|v| v.trim().starts_with("Enabled"))
            .ok_or(format!("the answer has no \"{key}\" line"))
    };
    Ok(Security {
        secure_boot: on("Secure Boot:")?,
        flash_encryption: on("Flash Encryption:")?,
    })
}
