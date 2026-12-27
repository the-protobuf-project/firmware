//! The parts of a project in C: the handle of tpp/firmware/app.h for each part, and the
//! entries of the table of handlers that a button adds.

use crate::emit_model::{PartDecl, Proj};

/// The two events of a button: the end of the name, and what happened.
const EVENTS: &[(&str, &str)] = &[("pressed", "went down"), ("released", "came up")];

/// An entry of the table that the runner calls for a part.
pub struct Event<'a> {
    /// The C name, such as button_pressed: the same as the member of an App in C++.
    pub name: String,
    /// The words of its comment.
    pub what: String,
    /// The part it belongs to.
    pub part: &'a PartDecl,
}

/// Returns the C type of the handle on a part, or None for a part with no C interface.
fn handle(ty: &str) -> Option<&'static str> {
    match ty {
        "tpp::fw::Led" | "tpp::fw::RgbLed" => Some("tpp_fw_led"),
        "tpp::fw::Button" => Some("tpp_fw_button"),
        "tpp::fw::AnalogSensor" => Some("tpp_fw_analog"),
        "tpp::fw::Dimmer" => Some("tpp_fw_dimmer"),
        _ => None,
    }
}

/// Returns the lines of the struct of the parts, or the error of a part with no C interface.
pub fn members(p: &Proj) -> Result<String, String> {
    let line = |x: &PartDecl| match handle(x.ty) {
        Some(ty) => Ok(format!("  {ty} {0}; /**< The part \"{0}\". */\n", x.name)),
        None => Err(format!(
            "{}: wiring.{}: this part has no C interface yet ({}). Use `language: cpp`.",
            x.at, x.name, x.ty
        )),
    };
    p.parts.iter().map(line).collect()
}

/// Returns the events of every button, in the order of the wiring.
pub fn events(p: &Proj) -> Vec<Event<'_>> {
    let buttons = p.parts.iter().filter(|x| x.button);
    buttons
        .flat_map(|x| {
            EVENTS.iter().map(move |(end, did)| Event {
                name: format!("{}_{end}", x.name),
                what: format!(
                    "Runs when the button \"{}\" {did} (debounced); optional.",
                    x.name
                ),
                part: x,
            })
        })
        .collect()
}
