//! The checks that need the pin table of the board (boards/NAME/pins.yaml of the runtime checkout): an analog sensor must sit on a pin with an ADC and a dimmer on a
//! pin that can carry a PWM. They run only when the parameter runtime= is given, as the board check does.

use crate::error::Error;
use crate::model::{Part, Pin, Wiring};
use crate::yaml::{self, Node, Value};
use std::path::Path;

/// Returns the numbers of a flow list node.
fn numbers(n: &Node) -> Vec<u32> {
    match &n.value {
        Value::List(items) => items
            .iter()
            .filter_map(|i| match &i.value {
                Value::Scalar(s) => s.text.parse().ok(),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Returns the node at the path of keys, if the maps have it.
fn dig<'a>(root: &'a Node, keys: &[&str]) -> Option<&'a Node> {
    let mut at = root;
    for k in keys {
        let Value::Map(entries) = &at.value else {
            return None;
        };
        at = &entries.iter().find(|e| e.key == *k)?.node;
    }
    Some(at)
}

/// Returns the pins that have an ADC and the pins that can carry a PWM, or why the table cannot be read.
fn table(path: &Path) -> Result<(Vec<u32>, Vec<u32>), String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let root = yaml::parse("pins.yaml", &text).map_err(|e| e.to_string())?;
    let mut adc = dig(&root, &["adc", "adc1"])
        .map(numbers)
        .unwrap_or_default();
    adc.extend(
        dig(&root, &["adc", "adc2"])
            .map(numbers)
            .unwrap_or_default(),
    );
    let pwm = dig(&root, &["pwm", "pins"])
        .map(numbers)
        .unwrap_or_default();
    Ok((adc, pwm))
}

/// Joins pin numbers for a message.
fn list(pins: &[u32]) -> String {
    pins.iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Checks the analog and PWM parts of the wiring against the pin table of its board under root.
pub(crate) fn check(w: &Wiring, root: &Path, out: &mut Vec<Error>) {
    let needs = |p: &Part| matches!(p.part_type.as_str(), "analog" | "dimmer");
    if !w.parts.iter().any(needs) {
        return;
    }
    let board = &w.build.board;
    let file = root
        .join("firmware/boards")
        .join(&board.value)
        .join("pins.yaml");
    let (adc, pwm) = match table(&file) {
        Ok(t) => t,
        Err(why) => {
            out.push(Error::BadValue {
                at: board.at.clone(),
                path: "build.board".into(),
                want: format!(
                    "a board with a readable pin table, firmware/boards/{}/pins.yaml ({why})",
                    board.value
                ),
                got: board.value.clone(),
            });
            return;
        }
    };
    for p in w.parts.iter().filter(|p| needs(p)) {
        let Some(pin) = p.pin.as_ref() else { continue };
        let Pin::Number(n) = pin.value else { continue };
        let (ok, what, set) = if p.part_type == "analog" {
            (adc.contains(&n), "an ADC", &adc)
        } else {
            (pwm.contains(&n), "a PWM output", &pwm)
        };
        if !ok {
            out.push(Error::BadValue {
                at: pin.at.clone(),
                path: format!("wiring.{}.pin", p.name),
                want: format!(
                    "a pin of the board {} that has {what}: {}",
                    board.value,
                    list(set)
                ),
                got: n.to_string(),
            });
        }
    }
}
