//! Tests of a write that fails: fw says what the flash may hold only as far as it
//! can tell, and shows the end of what esptool said. No port is opened.

use crate::flash_fx::{flash, one_board};

/// What esptool 5.7 says before it changes the first byte.
const BEGUN: &str = "esptool v5.7.0\nConnected to ESP32-S3 on PORT:\n\nWriting 'boot.bin' at 0x00000000...\nFlash will be ... from 0x00000000 to 0x00005fff...\n";

/// Runs a flash whose write says this and fails; the error.
fn failed(said: &str) -> String {
    let (fx, _) = one_board("ff");
    fx.say("version.txt", "esptool v5.7.0\n5.7.0\n");
    fx.say("writefail", said);
    let e = flash(&fx, &["--yes"], None).0.expect_err("the write fails");
    assert!(
        e.contains("Your backup of the flash before the write"),
        "{e}"
    );
    assert!(e.contains("A fatal error occurred: no"), "{e}");
    e
}

#[test]
fn a_write_that_never_began_is_not_called_half_written() {
    for said in [
        "",
        "Traceback\nModuleNotFoundError: No module named 'x'\n",
        "esptool v5.7.0\nConnecting......................................\n",
        "esptool v5.7.0\nConnected to ESP32-S3 on PORT:\nUploading stub flasher...\n",
    ] {
        let e = failed(said);
        assert!(e.contains("the write did not begin"), "{said}: {e}");
        assert!(!e.contains("half-written"), "{said}: {e}");
    }
}

#[test]
fn a_write_that_began_may_be_half_written() {
    for said in [BEGUN, "Flash will be ... from 0x0\n"] {
        let e = failed(said);
        assert!(
            e.contains("after it had begun") && e.contains("half-written"),
            "{e}"
        );
    }
}

#[test]
fn an_esptool_that_was_stopped_from_outside_leaves_it_open() {
    let (fx, _) = one_board("ff-kill");
    fx.say("writekill", "");
    let e = flash(&fx, &["--yes"], None).0.expect_err("killed");
    assert!(e.contains("fw cannot tell whether it had begun"), "{e}");
    assert!(
        e.contains("half-written") && e.contains("Your backup"),
        "{e}"
    );
}

#[test]
fn the_error_has_the_end_and_not_every_line_of_progress() {
    let mut said = BEGUN.to_owned();
    for i in 0..400 {
        said += &format!(
            "Writing at {:#010x} [==>   ] {:>5}% {i}/400 bytes...\n",
            i * 0x400,
            i / 4
        );
    }
    let e = failed(&said);
    assert!(e.lines().count() < 20, "{} lines: {e}", e.lines().count());
    assert!(
        e.contains(" 399/400 bytes") && !e.contains(" 398/400"),
        "{e}"
    );
}
