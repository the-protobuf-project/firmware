//! Tests of the button, analog and dimmer parts: reading, the generated code, and the pin-table checks.

use crate::check::{Rules, check};
use crate::emit::app;
use crate::emit_model::project;
use crate::read::read;
use kiln_abi::irv1;

/// The head of a wiring file.
const HEAD: &str = "firmware: v1\nname: x\nproto: x.proto\nbuild:\n  board: esp32s3\n  framework: esp-idf\n  transports: [serial]\nwiring:\n";

/// A pin table with the lists the checks read.
const PINS: &str = "pin_table: v1\nboard: esp32s3\nadc:\n  adc1: [1, 2, 3]\n  adc2: [11, 12]\n  mark: checked\npwm:\n  pins: [4, 5, 6]\n  mark: assumed\n";

/// A graph with one service and one method.
fn graph() -> irv1::File {
    let mut f = irv1::File {
        package: "x.v1".into(),
        ..Default::default()
    };
    f.node.name = "x/v1/x.proto".into();
    let mut s = irv1::Service::default();
    s.node.name = "x.v1.Svc".into();
    let mut m = irv1::Method {
        input: "x.v1.Req".into(),
        output: "x.v1.Res".into(),
        ..Default::default()
    };
    m.node.name = "x.v1.Svc.Get".into();
    s.methods.push(m);
    f.services.push(s);
    for n in ["Req", "Res"] {
        let mut m = irv1::Message::default();
        m.node.name = format!("x.v1.{n}");
        f.messages.push(m);
    }
    f
}

/// The application text for the parts, or the errors of the wiring.
fn text(parts: &str) -> String {
    let w = read("t.yaml", &format!("{HEAD}{parts}")).expect("reads");
    app(
        &project(&graph(), "{\"max_message\": 244}", &w).expect("project"),
        "//",
    )
}

/// Checks the parts against a pin table in a folder of its own.
fn pins(parts: &str, name: &str) -> Vec<String> {
    let root = std::env::temp_dir().join(format!("fw-parts-{}-{name}", std::process::id()));
    let dir = root.join("firmware/boards/esp32s3");
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("pins.yaml"), PINS).expect("table");
    let w = read("t.yaml", &format!("{HEAD}{parts}")).expect("reads");
    let rules = Rules {
        release: false,
        runtime: Some(root.clone()),
    };
    let out = check(&w, &rules).iter().map(ToString::to_string).collect();
    let _ = std::fs::remove_dir_all(root);
    out
}

#[test]
fn a_button_gets_its_pull_and_debounce_and_is_watched() {
    let t = text(
        "  b:\n    part: button\n    pin: 7\n    active: low\n    pull: up\n    debounce_ms: 50\n",
    );
    assert!(
        t.contains("tpp::fw::Button b{::x::kWiring[0], tpp::fw::Button::Pull::Up, 50}"),
        "{t}"
    );
    assert!(
        t.contains("runner.watch(parts.b, tpp::fw::Hook<bool>"),
        "{t}"
    );
    assert!(
        t.contains("a.b_pressed()") && t.contains("a.b_released()"),
        "{t}"
    );
}

#[test]
fn a_button_without_a_pull_takes_the_one_that_fits_its_level() {
    let t = text("  b:\n    part: button\n    pin: 7\n    active: low\n");
    assert!(t.contains("Pull::Up, 30}"), "{t}");
    let t = text("  b:\n    part: input\n    pin: 7\n");
    assert!(t.contains("Pull::Down, 30}"), "{t}");
}

#[test]
fn an_analog_part_and_a_dimmer_are_declared() {
    let t = text(
        "  pot:\n    part: analog\n    pin: 1\n  fan:\n    part: dimmer\n    pin: 4\n    safe: \"off\"\n    pwm_hz: 20000\n",
    );
    assert!(
        t.contains("tpp::fw::AnalogSensor pot{::x::kWiring[0]}"),
        "{t}"
    );
    assert!(
        t.contains("tpp::fw::Dimmer fan{::x::kWiring[1], 20000}"),
        "{t}"
    );
    assert!(!t.contains("runner.watch"), "{t}");
}

#[test]
fn a_dimmer_has_a_safe_value_like_every_output() {
    let w = read(
        "t.yaml",
        &format!("{HEAD}  fan:\n    part: dimmer\n    pin: 4\n"),
    )
    .expect("reads");
    let e = check(&w, &Rules::default());
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0].to_string().contains("wiring.fan"), "{}", e[0]);
}

#[test]
fn a_bad_pull_or_a_zero_time_is_refused() {
    for bad in ["pull: sideways", "debounce_ms: 0", "pwm_hz: 0"] {
        let r = read(
            "t.yaml",
            &format!("{HEAD}  b:\n    part: button\n    pin: 7\n    {bad}\n"),
        );
        assert!(r.is_err(), "{bad}");
    }
}

#[test]
fn an_analog_pin_without_an_adc_is_refused_from_the_pin_table() {
    assert!(pins("  pot:\n    part: analog\n    pin: 11\n", "a").is_empty());
    let e = pins("  pot:\n    part: analog\n    pin: 5\n", "b");
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(
        e[0].contains("wiring.pot.pin") && e[0].contains("1, 2, 3, 11, 12"),
        "{}",
        e[0]
    );
}

/// With TPP_RUNTIME_CPP set, the real pin table of the board is read: ADC on GPIO 1 to 20, PWM on the usable pins.
#[test]
fn the_real_pin_table_of_the_esp32s3_is_read() {
    let Ok(root) = std::env::var("TPP_RUNTIME_CPP") else {
        return;
    };
    let rules = Rules {
        release: false,
        runtime: Some(root.into()),
    };
    let ok = format!(
        "{HEAD}  pot:\n    part: analog\n    pin: 4\n  fan:\n    part: dimmer\n    pin: 5\n    safe: \"off\"\n"
    );
    assert!(check(&read("t.yaml", &ok).expect("reads"), &rules).is_empty());
    let bad = format!(
        "{HEAD}  pot:\n    part: analog\n    pin: 21\n  fan:\n    part: dimmer\n    pin: 3\n    safe: \"off\"\n"
    );
    assert_eq!(
        check(&read("t.yaml", &bad).expect("reads"), &rules).len(),
        2
    );
}

#[test]
fn a_pwm_frequency_above_the_limit_is_refused_when_generating() {
    let at = |hz: u32| {
        let y = format!(
            "{HEAD}  fan:\n    part: dimmer\n    pin: 4\n    safe: \"off\"\n    pwm_hz: {hz}\n"
        );
        check(&read("t.yaml", &y).expect("reads"), &Rules::default())
    };
    assert!(at(crate::emit_parts::MAX_PWM_HZ).is_empty());
    let e = at(crate::emit_parts::MAX_PWM_HZ + 1);
    assert_eq!(e.len(), 1, "{e:?}");
    let t = e[0].to_string();
    assert!(
        t.contains("wiring.fan.pwm_hz") && t.contains("1 to 40000 Hz") && t.contains("40001"),
        "{t}"
    );
}

/// With TPP_RUNTIME_CPP set, the limit of the generator is the limit of the device library.
#[test]
fn the_limit_is_the_one_of_the_device_library() {
    let Ok(root) = std::env::var("TPP_RUNTIME_CPP") else {
        return;
    };
    let h = std::fs::read_to_string(format!("{root}/firmware/include/tpp/hw_analog.h"))
        .expect("header");
    let line = h
        .lines()
        .find(|l| l.starts_with("#define TPP_HW_PWM_MAX_HZ"))
        .expect("define");
    let n: u32 = line
        .split_whitespace()
        .nth(2)
        .expect("value")
        .trim_end_matches('u')
        .parse()
        .expect("number");
    assert_eq!(n, crate::emit_parts::MAX_PWM_HZ);
}

#[test]
fn a_dimmer_pin_that_cannot_carry_a_pwm_is_refused_from_the_pin_table() {
    assert!(
        pins(
            "  fan:\n    part: dimmer\n    pin: 5\n    safe: \"off\"\n",
            "c"
        )
        .is_empty()
    );
    let e = pins(
        "  fan:\n    part: dimmer\n    pin: 1\n    safe: \"off\"\n",
        "d",
    );
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0].contains("PWM") && e[0].contains("4, 5, 6"), "{}", e[0]);
}
