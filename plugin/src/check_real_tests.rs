//! Tests of the build checks on two real files of the examples.

use crate::check::{Rules, check};
use crate::read::read;

/// Reads one of the real files of the firmware repository.
fn real(name: &str, rules: &Rules) -> Vec<String> {
    let path = format!(
        "{}/../examples/{name}/firmware.yaml",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let w =
        read(&format!("examples/{name}/firmware.yaml"), &text).unwrap_or_else(|e| panic!("{e}"));
    check(&w, rules).iter().map(ToString::to_string).collect()
}

/// The real Blink file says `pin: unknown` until the board is chosen. It may
/// be set while this runs, so the test accepts only the pin error, or none.
#[test]
fn blink_is_refused_only_for_its_pin() {
    let e = real("blink", &Rules::default());
    assert!(e.len() <= 1, "{e:?}");
    assert!(
        e.iter()
            .all(|m| m.starts_with("examples/blink/firmware.yaml:")
                && m.contains("wiring.led.pin is not set.")),
        "{e:?}"
    );
}

#[test]
fn parking_is_refused_for_its_open_pins_and_kinds() {
    let e = real("parking", &Rules::default());
    assert_eq!(
        e.iter().filter(|m| m.contains(".pin is not set.")).count(),
        2,
        "{e:?}"
    );
    assert_eq!(
        e.iter().filter(|m| m.contains(".kind is not set.")).count(),
        2,
        "{e:?}"
    );
    assert_eq!(e.len(), 4);
}
