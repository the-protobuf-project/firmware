//! The save of the board's whole flash: where it goes, its name, its file mode.

use crate::fsx::{R, io};
use std::fs::{self, OpenOptions};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The time as `YYYYMMDD-HHMMSS` (UTC) from seconds since 1970.
pub fn stamp(secs: u64) -> String {
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Civil date from a day count (Howard Hinnant's algorithm).
    let z = i64::try_from(days).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The file of a save: `build/backup/MAC-DATE.bin` in the project.
pub fn path(project: &Path, mac: &str, secs: u64) -> PathBuf {
    project
        .join("build/backup")
        .join(format!("{mac}-{}.bin", stamp(secs)))
}

/// Makes the file empty with mode 0600, so the secrets of the flash are never readable by others. An existing file is never reused.
pub fn create(p: &Path) -> R<()> {
    if let Some(dir) = p.parent() {
        io("make the folder", dir, fs::create_dir_all(dir))?;
    }
    io(
        "make the backup file",
        p,
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(p),
    )?;
    io(
        "set the mode of",
        p,
        fs::set_permissions(p, fs::Permissions::from_mode(0o600)),
    )
}

/// Checks that the file has exactly `want` bytes.
pub fn check_size(p: &Path, want: u64) -> Result<(), String> {
    let got = fs::metadata(p)
        .map(|m| m.len())
        .map_err(|e| e.to_string())?;
    if got == want {
        Ok(())
    } else {
        Err(format!("the file has {got} bytes, the flash has {want}"))
    }
}
