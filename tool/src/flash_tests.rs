//! Tests of the stops of `fw flash`: no board, two boards, a wrong chip, a wrong
//! flash size, secure boot, no answer. Fake vendor programs; no board is opened.

use crate::fakes::Fx;
use crate::fakes::{flash_id, security};
use crate::flash_fx::{flash, nothing_after_the_check, one_board};

#[test]
fn no_board_prints_the_designs_text_and_stops() {
    let fx = Fx::new("f-none");
    let (r, say) = flash(&fx, &["--yes"], Some(true));
    assert_eq!(r, Ok(1));
    assert!(
        say.text()
            .contains("No ESP32 board was found on any serial port."),
        "{}",
        say.text()
    );
    assert!(
        say.text()
            .contains("hold BOOT, press and release RESET (EN)")
    );
    assert!(
        fx.calls().iter().all(|c| !c.contains("--port")),
        "no port was tried: {:?}",
        fx.calls()
    );
    let _ = fx.port("cu.usbmodem9", false);
    let (r, say) = flash(&fx, &[], Some(true));
    assert_eq!(r, Ok(1));
    assert!(
        say.text().contains("ports tried:") && say.text().contains("cu.usbmodem9"),
        "{}",
        say.text()
    );
    assert!(nothing_after_the_check(&fx));
}

#[test]
fn two_boards_stop_and_ask_for_a_port() {
    let fx = Fx::new("f-two");
    let (p1, p2) = (fx.port("cu.usbmodem1", true), fx.port("cu.usbmodem2", true));
    let (r, say) = flash(&fx, &["--yes"], Some(true));
    assert_eq!(r, Ok(1));
    let t = say.text();
    assert!(
        t.contains(&p1) && t.contains(&p2) && t.contains("--port"),
        "{t}"
    );
    assert!(
        fx.calls().iter().all(|c| !c.contains("get_security_info")),
        "{:?}",
        fx.calls()
    );
    let (r, _) = flash(&fx, &["--yes", "--port", &p2], Some(true));
    assert_eq!(r, Ok(0), "--port picks one");
}

#[test]
fn a_wrong_chip_stops_with_no_way_on_and_shows_both() {
    let (fx, _) = one_board("f-chip");
    fx.say("flash_id.txt", &flash_id("ESP32-C3 (revision v0.4)", "8MB"));
    let (r, say) = flash(&fx, &["--yes"], Some(true));
    assert_eq!(r, Ok(1));
    let t = say.text();
    assert!(
        t.contains("ESP32-C3 (revision v0.4)")
            && t.contains("esp32s3")
            && t.contains("There is no option to go on"),
        "{t}"
    );
    assert!(nothing_after_the_check(&fx));
}

#[test]
fn a_wrong_flash_size_stops_with_no_way_on() {
    let (fx, _) = one_board("f-size");
    fx.say(
        "flash_id.txt",
        &flash_id("ESP32-S3 (QFN56) (revision v0.1)", "4MB"),
    );
    let (r, say) = flash(&fx, &["--yes"], Some(true));
    assert_eq!(r, Ok(1));
    let t = say.text();
    assert!(
        t.contains("4MB") && t.contains("8MB") && t.contains("There is no option to go on"),
        "both are shown: {t}"
    );
    assert!(nothing_after_the_check(&fx));
}

#[test]
fn secure_boot_or_flash_encryption_on_stops_before_the_save() {
    for (boot, enc, name) in [
        (true, false, "secure boot"),
        (false, true, "flash encryption"),
    ] {
        let (fx, _) = one_board(&format!("f-sec-{boot}"));
        fx.say("security.txt", &security(boot, enc));
        let (r, say) = flash(&fx, &["--yes"], Some(true));
        assert_eq!(r, Ok(1));
        assert!(
            say.text().contains(&format!("{name} is on")),
            "{}",
            say.text()
        );
        assert!(nothing_after_the_check(&fx));
    }
    let (fx, _) = one_board("f-sec-unknown");
    fx.say("security.txt", "something nobody promised\n");
    assert_eq!(
        flash(&fx, &["--yes"], Some(true)).0,
        Ok(1),
        "an answer that is not known is a stop"
    );
    assert!(nothing_after_the_check(&fx));
}

#[test]
fn without_a_yes_and_a_terminal_or_with_a_no_nothing_is_saved_or_written() {
    for answer in [None, Some(false)] {
        let (fx, _) = one_board("f-ask");
        let (r, say) = flash(&fx, &[], answer);
        assert_eq!(r, Ok(1));
        assert!(
            say.text().contains("Not written") || say.text().contains("not written"),
            "{}",
            say.text()
        );
        assert!(nothing_after_the_check(&fx));
        assert!(!fx.project.join("build/backup").exists());
    }
}
