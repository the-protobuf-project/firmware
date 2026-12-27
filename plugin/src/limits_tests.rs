//! Tests of the limits of the device library: parts, buttons and dimmers.

use crate::check::{Rules, check};
use crate::parts_tests::HEAD;
use crate::read::read;

/// The errors of a wiring made of the given parts: (name, part type, extra lines).
fn errors(parts: &[(&str, &str)], extra: &str) -> Vec<String> {
    let mut y = HEAD.to_string();
    for (i, (name, ty)) in parts.iter().enumerate() {
        let safe = if matches!(*ty, "led" | "output" | "dimmer") {
            "    safe: \"off\"\n"
        } else {
            ""
        };
        y.push_str(&format!(
            "  {name}:\n    part: {ty}\n    pin: {}\n{safe}",
            i + 1
        ));
    }
    y.push_str(extra);
    let w = read("t.yaml", &y).expect("reads");
    check(&w, &Rules::default())
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn nine_parts_are_refused_and_eight_are_not() {
    let names: Vec<String> = (1..=9).map(|i| format!("l{i}")).collect();
    let parts = |n: usize| -> Vec<(&str, &str)> {
        names[..n].iter().map(|s| (s.as_str(), "led")).collect()
    };
    assert!(errors(&parts(8), "").is_empty());
    let e = errors(&parts(9), "");
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(
        e[0].contains("t.yaml:")
            && e[0].contains("wiring.l9")
            && e[0].contains("kMaxParts")
            && e[0].contains("8"),
        "{}",
        e[0]
    );
}

#[test]
fn five_buttons_are_refused_and_the_claim_button_counts_once() {
    let b = ["b1", "b2", "b3", "b4", "b5"].map(|n| (n, "button"));
    assert!(errors(&b[..4], "claim: b4\n").is_empty());
    let e = errors(&b, "claim: b1\n");
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(
        e[0].contains("wiring.b5")
            && e[0].contains("button number 5")
            && e[0].contains("kMaxWatches")
            && e[0].contains("claim"),
        "{}",
        e[0]
    );
}

#[test]
fn five_dimmers_are_refused() {
    let d = ["d1", "d2", "d3", "d4", "d5"].map(|n| (n, "dimmer"));
    assert!(errors(&d[..4], "").is_empty());
    let e = errors(&d, "");
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(
        e[0].contains("wiring.d5") && e[0].contains("dimmer number 5"),
        "{}",
        e[0]
    );
}

/// With TPP_RUNTIME_CPP set, the limits of the generator are those of the runtime's own files.
#[test]
fn the_limits_are_those_of_the_device_library() {
    let Ok(root) = std::env::var("TPP_RUNTIME_CPP") else {
        return;
    };
    let num = |file: &str, key: &str| -> usize {
        let t = std::fs::read_to_string(format!("{root}/{file}")).expect("file");
        let l = t
            .lines()
            .find(|l| l.contains(&format!("{key} =")) || l.contains(&format!("define {key} ")))
            .unwrap_or_else(|| panic!("{key} in {file}"));
        let v = l
            .split(key)
            .nth(1)
            .expect("after")
            .trim_start_matches([' ', '=']);
        let v = v.trim_start_matches(|c: char| !c.is_ascii_digit() && c != ' ');
        v.chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .expect("number")
    };
    let runner = "firmware/include/tpp/firmware/runner.hpp";
    assert_eq!(num(runner, "kMaxParts"), crate::limits::MAX_PARTS);
    assert_eq!(num(runner, "kMaxWatches"), crate::limits::MAX_BUTTONS);
    assert_eq!(
        num(
            "firmware/hw/sim/include/tpp/hw_sim_analog.hpp",
            "kPwmChannels"
        ),
        crate::limits::MAX_DIMMERS
    );
    assert_eq!(
        num("firmware/hw/esp-idf/pwm.c", "kSlots"),
        crate::limits::MAX_DIMMERS
    );
}
