//! The pin table of a board, RUNTIME/firmware/boards/BOARD/pins.yaml, read for
//! the device: which pins the chip has, and which the board needs for itself.
//! A pin that is only good as an input (a boot pin) counts as needed by the
//! board, because a general pin command must not reach it.

use crate::read_cx::{Cx, find};
use crate::yaml::{self, Entry, Node, Pos, Value};
use std::path::Path;

/// The pins of a board as two sets, one bit for each pin.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PinTable {
    /// The chip, in the short form that describe answers (esp32s3).
    pub chip: String,
    /// The pins that the chip has.
    pub exist: u64,
    /// The pins that no command may reach.
    pub refused: u64,
    /// The pins that can read a voltage.
    pub adc: u64,
    /// The pins that can carry a PWM.
    pub pwm: u64,
}

/// Reads a list of pin numbers into a set.
fn pins(cx: &Cx, n: &Node, path: &str) -> Result<u64, String> {
    let want = "a list of pin numbers from 0 to 63";
    let Value::List(items) = &n.value else {
        return Err(cx.bad(n, path, want).to_string());
    };
    items.iter().try_fold(0, |set, i| {
        match cx.number(i, path, want).map_err(|e| e.to_string())? {
            pin @ 0..=63 => Ok(set | 1 << pin),
            _ => Err(cx.bad(i, path, want).to_string()),
        }
    })
}

/// Returns the value of a key that the table must have.
fn need<'n>(cx: &Cx, map: &'n [Entry], key: &str, path: &str) -> Result<&'n Node, String> {
    let top = Pos { line: 1, col: 1 };
    cx.required(map, top, path, key, "The pin table of a board has it.")
        .map_err(|e| e.to_string())
}

/// Reads the table text. file names it in the messages.
pub fn read(file: &str, text: &str) -> Result<PinTable, String> {
    let root = yaml::parse(file, text).map_err(|e| e.to_string())?;
    let cx = Cx { file };
    let text_of = |e: crate::error::Error| e.to_string();
    let map = cx.map(&root, "pins.yaml").map_err(text_of)?;
    let group = |n: &Node, path: &str| {
        let m = cx.map(n, path).map_err(text_of)?;
        pins(&cx, need(&cx, m, "pins", &format!("{path}."))?, path)
    };
    let chip = cx
        .word(need(&cx, map, "chip", "")?, "chip", &[])
        .map_err(text_of)?;
    let mut refused = find(map, "input_only").map_or(Ok(0), |n| group(n, "input_only"))?;
    for e in cx
        .map(need(&cx, map, "refused", "")?, "refused")
        .map_err(text_of)?
    {
        refused |= group(&e.node, &format!("refused.{}", e.key))?;
    }
    let mut adc = 0;
    if let Some(n) = find(map, "adc") {
        let units = cx.map(n, "adc").map_err(text_of)?;
        for unit in ["adc1", "adc2"] {
            adc |= find(units, unit).map_or(Ok(0), |n| pins(&cx, n, &format!("adc.{unit}")))?;
        }
    }
    let pwm = find(map, "pwm").map_or(Ok(0), |n| group(n, "pwm"))?;
    Ok(PinTable {
        chip: chip
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect(),
        exist: group(need(&cx, map, "exist", "")?, "exist")?,
        refused,
        adc,
        pwm,
    })
}

/// Finds and reads the table of a board in the runtime-cpp checkout.
pub fn load(runtime: Option<&str>, board: &str) -> Result<PinTable, String> {
    let Some(root) = runtime else {
        return Err("parameter runtime: is not set. device_service: true needs the pin table of the board, which is in the runtime-cpp checkout: runtime=PATH.".into());
    };
    let path = Path::new(root)
        .join("firmware/boards")
        .join(board)
        .join("pins.yaml");
    let shown = format!("firmware/boards/{board}/pins.yaml");
    let text = std::fs::read_to_string(&path).map_err(|e| {
        format!("{shown}: cannot read the pin table of the board in the runtime-cpp checkout: {e}. device_service: true needs it, to refuse the pins the board uses itself.")
    })?;
    read(&shown, &text)
}
