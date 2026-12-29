//! Tests of the sketch: the order of the start, and what Arduino's own preprocessing needs.

use crate::emit_entry::app_main_cpp;
use crate::emit_model::Proj;
use crate::emit_sketch::sketch;

/// A project named lamp.
fn lamp(device: bool) -> Proj {
    Proj {
        name: "lamp".into(),
        ns: "lamp::v1".into(),
        device,
        ..Proj::default()
    }
}

/// The place of each text, which must be there.
fn places(text: &str, words: &[&str]) -> Vec<usize> {
    words
        .iter()
        .map(|w| text.find(w).unwrap_or_else(|| panic!("{w} in {text}")))
        .collect()
}

#[test]
fn setup_starts_in_the_order_of_app_main() {
    let steps = [
        "app.wire(runner)",
        "runner.boot(",
        "if (!wired) return;",
        "Connect(store, \"uart0\", lamp::v1::LinkConfig())",
        "app.bind(conn.value(), runner)",
        "runner.start(",
    ];
    for t in [app_main_cpp(&lamp(false), "//"), sketch(&lamp(false), "//")] {
        let at = places(&t, &steps);
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?} in {t}");
    }
}

#[test]
fn with_usb_the_link_opens_the_chips_own_socket() {
    let p = Proj {
        usb: true,
        ..lamp(false)
    };
    let t = sketch(&p, "//");
    places(
        &t,
        &[
            "Connect(store, \"usb\", lamp::v1::LinkConfig())",
            "must not call Serial.begin()",
        ],
    );
    assert!(!t.contains("uart0"), "{t}");
}

#[test]
fn loop_runs_the_runner_and_never_spins() {
    let t = sketch(&lamp(false), "//");
    let at = places(
        &t,
        &["void loop() {", "tpp_fw_running->run()", "delay(1000)"],
    );
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{t}");
}

#[test]
fn arduinos_preprocessing_finds_two_plain_functions() {
    let t = sketch(&lamp(false), "//");
    let functions: Vec<&str> = t
        .lines()
        .filter(|l| l.starts_with("void ") || (l.ends_with(") {") && !l.starts_with(' ')))
        .collect();
    assert_eq!(functions, ["void setup() {", "void loop() {"]);
    // The device library fills this hook of the core itself; a second one would not link.
    assert!(!t.contains("verifyRollbackLater"));
    assert!(!t.contains('@'), "every place is filled: {t}");
}

#[test]
fn the_libraries_come_first_and_the_stack_is_asked_for() {
    let t = sketch(&lamp(false), "//");
    let at = places(
        &t,
        &[
            "#include <nanopb.h>",
            "#include <tpp_link.h>",
            "#include <tpp_firmware.h>",
            "#include <lamp_messages.h>",
            "#include \"app.hpp\"",
            "#define TPP_FW_LOOP_STACK 8192",
            "SET_LOOP_TASK_STACK_SIZE(TPP_FW_LOOP_STACK)",
        ],
    );
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{t}");
    assert!(!t.contains("tpp_device.h"));
    assert!(sketch(&lamp(true), "//").contains("#include <tpp_device.h>"));
}
