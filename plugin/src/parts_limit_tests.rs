//! Tests of what the parts are refused for: the pin table of the board and the highest PWM frequency.

use crate::check::Rules;
use crate::check::check;
use crate::parts_tests::{HEAD, pins};
use crate::read::read;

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
fn a_pwm_frequency_outside_the_limits_is_refused_when_generating() {
    let at = |hz: u32| {
        let y = format!(
            "{HEAD}  fan:\n    part: dimmer\n    pin: 4\n    safe: \"off\"\n    pwm_hz: {hz}\n"
        );
        check(&read("t.yaml", &y).expect("reads"), &Rules::default())
    };
    assert!(at(crate::emit_parts::MAX_PWM_HZ).is_empty());
    assert!(at(crate::emit_parts::MIN_PWM_HZ).is_empty());
    assert_eq!(at(crate::emit_parts::MIN_PWM_HZ - 1).len(), 1);
    let e = at(crate::emit_parts::MAX_PWM_HZ + 1);
    assert_eq!(e.len(), 1, "{e:?}");
    let t = e[0].to_string();
    assert!(
        t.contains("wiring.fan.pwm_hz") && t.contains("10 to 40000 Hz") && t.contains("40001"),
        "{t}"
    );
}

/// With TPP_RUNTIME_CPP set, the limits of the generator are those of the device library.
#[test]
fn the_limits_are_those_of_the_device_library() {
    let Ok(root) = std::env::var("TPP_RUNTIME_CPP") else {
        return;
    };
    let h = std::fs::read_to_string(format!("{root}/firmware/include/tpp/hw_analog.h"))
        .expect("header");
    let value = |name: &str| -> u32 {
        let start = format!("#define {name} ");
        let line = h.lines().find(|l| l.starts_with(&start)).expect("define");
        let word = line.split_whitespace().nth(2).expect("value");
        word.trim_end_matches('u').parse().expect("number")
    };
    assert_eq!(value("TPP_HW_PWM_MAX_HZ"), crate::emit_parts::MAX_PWM_HZ);
    assert_eq!(value("TPP_HW_PWM_MIN_HZ"), crate::emit_parts::MIN_PWM_HZ);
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
