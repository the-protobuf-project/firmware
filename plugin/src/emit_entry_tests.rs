//! Tests of the two entries: boot() runs before anything may stop the start.

use crate::emit_entry::{app_main_cpp, main_cpp};
use crate::emit_model::Proj;

#[test]
fn both_entries_boot_before_they_give_up_on_a_failed_wire() {
    let p = Proj::default();
    for t in [main_cpp(&p, "//"), app_main_cpp(&p, "//")] {
        let wire = t.find("app.wire(runner)").expect("wire");
        let boot = t.find("runner.boot(").expect("boot");
        let give_up = t.find("if (!wired)").expect("test of wire");
        assert!(wire < boot && boot < give_up, "{t}");
        assert!(!t.contains("if (!app.wire(runner))"), "{t}");
        assert!(
            !t.contains("const bool wired"),
            "wire() may give a Status, which has no implicit bool: {t}"
        );
        assert!(t.contains("boot() runs even when wire() failed"), "{t}");
    }
}

#[test]
fn usb_opens_the_usb_line_and_refuses_a_console_on_it() {
    let uart = app_main_cpp(&Proj::default(), "//");
    assert!(uart.contains("Connect(store, \"uart0\",") && !uart.contains("sdkconfig.h"));
    let p = Proj {
        usb: true,
        ..Proj::default()
    };
    let t = app_main_cpp(&p, "//");
    assert!(
        t.contains("Connect(store, \"usb\",") && !t.contains("uart0"),
        "{t}"
    );
    assert!(
        t.contains("#if CONFIG_ESP_CONSOLE_USB_SERIAL_JTAG || CONFIG_ESP_CONSOLE_SECONDARY_USB_SERIAL_JTAG\n#error"),
        "{t}"
    );
}
