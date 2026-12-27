//! Helpers of the tests: temporary folders and fake tools.

use crate::fsx::Scratch;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Makes a new empty folder in the temporary folder; it is removed on drop.
pub fn temp(name: &str) -> Scratch {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("fw-test-{}-{n}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("make the test folder");
    Scratch(dir)
}

/// Writes a file, making its folders.
pub fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("a parent folder")).expect("make folders");
    fs::write(path, text).expect("write the file");
}

/// Writes a fake tool: a file that can be run.
pub fn exe(path: &Path) {
    put(path, "#!/bin/sh\nexit 0\n");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("make it runnable");
}

/// Strings of a list, owned.
pub fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| (*s).to_owned()).collect()
}
