//! What the generated application base needs to know about the parts that take more than a wiring row: the extra constructor arguments of a button and a dimmer,
//! and the code that watches the buttons.

use crate::emit_model::{PartDecl, Proj, ident};
use crate::model::{Level, Part, Pin, Role, Wiring};
use std::fmt::Write;

/// The highest PWM frequency a dimmer may ask for, in Hz: TPP_HW_PWM_MAX_HZ of tpp/hw_analog.h in the runtime (a test compares the two when TPP_RUNTIME_CPP is set).
pub const MAX_PWM_HZ: u32 = 40_000;
/// The lowest one: TPP_HW_PWM_MIN_HZ, compared in the same test.
pub const MIN_PWM_HZ: u32 = 10;
/// The PWM frequency of a dimmer that does not say one, in Hz.
pub const DEFAULT_PWM_HZ: u32 = 1000;
/// The settling time of a button that does not say one, in ms.
pub const DEFAULT_DEBOUNCE_MS: u32 = 30;

/// The extra constructor arguments of a button: its pull (written, or the one that matches the active level: a button to ground has a pull-up) and its settling time.
pub fn button_args(p: &Part) -> String {
    let pull = match p.pull.as_ref().map(|x| x.value.as_str()) {
        Some("up") => "Up",
        Some("down") => "Down",
        Some(_) => "None",
        None if p.active == Level::Low => "Up",
        None => "Down",
    };
    let ms = p
        .debounce_ms
        .as_ref()
        .map_or(DEFAULT_DEBOUNCE_MS, |d| d.value);
    format!(", tpp::fw::Button::Pull::{pull}, {ms}")
}

/// The extra constructor argument of a dimmer: its PWM frequency.
pub fn dimmer_args(p: &Part) -> String {
    format!(
        ", {}",
        p.pwm_hz.as_ref().map_or(DEFAULT_PWM_HZ, |d| d.value)
    )
}

/// Returns the lines of bind() that watch every button: each change that settles calls NAME_pressed() or NAME_released() of the owner's class, if it has them.
pub fn watches(p: &Proj) -> String {
    let mut o = String::new();
    for x in p.parts.iter().filter(|x| x.button) {
        let n = &x.name;
        let _ = write!(
            o,
            "    if (st) st = runner.watch(parts.{n}, tpp::fw::Hook<bool>([app](bool down) {{\n      (void)app;  // unused when the App has neither method\n      if constexpr (requires(App& a) {{ a.{n}_pressed(); }}) {{ if (down) app->{n}_pressed(); }}\n      if constexpr (requires(App& a) {{ a.{n}_released(); }}) {{ if (!down) app->{n}_released(); }}\n    }}));\n"
        );
    }
    o
}

/// The parts that the app base holds, one for each row of kWiring.
pub fn decls(w: &Wiring) -> Vec<PartDecl> {
    let rows = w
        .parts
        .iter()
        .filter(|p| matches!(p.pin.as_ref().map(|p| &p.value), Some(Pin::Number(_))));
    rows.enumerate()
        .filter_map(|(row, p)| {
            let ws = p.kind.as_ref().is_some_and(|k| k.value == "ws2812");
            let (ty, args) = match p.role {
                Role::Output if ws => ("tpp::fw::RgbLed", String::new()),
                Role::Output if p.part_type == "dimmer" => ("tpp::fw::Dimmer", dimmer_args(p)),
                Role::Output => ("tpp::fw::Led", String::new()),
                Role::Input => ("tpp::fw::Button", button_args(p)),
                Role::Sensor if p.part_type == "analog" => ("tpp::fw::AnalogSensor", String::new()),
                Role::Sensor => return None,
            };
            Some(PartDecl {
                ty,
                name: ident(&p.name),
                at: p.at.to_string(),
                row,
                args,
                button: p.role == Role::Input,
            })
        })
        .collect()
}
