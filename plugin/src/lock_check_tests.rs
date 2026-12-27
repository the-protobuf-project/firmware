//! Tests of the check of link.lock against device_service and claim (id 32).

use crate::lock_check::{check, method_32};
use crate::read::read;

/// A lock whose id 32 is the given method.
fn lock(m32: &str) -> String {
    format!(
        "version: 1\nentries:\n  - id: 32\n    kind: call\n    name: {m32}\n    hash: 1\n  - id: 33\n    kind: call\n    name: x.v1.X.Y\n"
    )
}

/// Writes a project folder with firmware.yaml and link.lock; returns the path of firmware.yaml and its text.
fn project(tag: &str, extra: &str, m32: &str) -> (String, String) {
    let dir = std::env::temp_dir().join(format!("fw-lock-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("link.lock"), lock(m32)).expect("lock");
    let y = format!(
        "firmware: v1\nname: x\nproto: x.proto\n{extra}build:\n  board: esp32s3\n  framework: esp-idf\n  transports: [serial]\nwiring:\n  led:\n    part: led\n    pin: 4\n    safe: \"off\"\n  key:\n    part: button\n    pin: 5\n"
    );
    (dir.join("firmware.yaml").display().to_string(), y)
}

const STD: &str = "tpp.firmware.v1.Device.ExecuteCommand";

#[test]
fn the_method_at_id_32_is_found() {
    assert_eq!(method_32(&lock(STD)).as_deref(), Some(STD));
    assert_eq!(method_32("version: 1\nentries: []\n"), None);
}

#[test]
fn a_claim_without_the_device_service_and_an_own_method_at_32_is_refused() {
    let (f, y) = project("a", "claim: key\n", "x.v1.X.Own");
    let w = read(&f, &y).expect("reads");
    let e = check(&f, &y, &w).expect_err("refused");
    assert!(
        e.contains("firmware.yaml:4:")
            && e.contains("claim")
            && e.contains("x.v1.X.Own")
            && e.contains("device_service: true"),
        "{e}"
    );
}

#[test]
fn the_device_service_with_another_method_at_32_is_refused() {
    let (f, y) = project("b", "device_service: true\n", "x.v1.X.Own");
    let w = read(&f, &y).expect("reads");
    let e = check(&f, &y, &w).expect_err("refused");
    assert!(
        e.contains("firmware.yaml:4:") && e.contains("device_service") && e.contains(STD),
        "{e}"
    );
}

#[test]
fn the_standard_method_at_32_passes_and_so_does_no_claim() {
    let (f, y) = project("c", "claim: key\n", STD);
    assert_eq!(check(&f, &y, &read(&f, &y).expect("reads")), Ok(()));
    let (f, y) = project("d", "", "x.v1.X.Own");
    assert_eq!(check(&f, &y, &read(&f, &y).expect("reads")), Ok(()));
}
