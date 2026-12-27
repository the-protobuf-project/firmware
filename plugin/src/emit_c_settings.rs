//! The settings of a project in C: a handle of tpp/firmware/app.h for each setting, by
//! name, and the entry settings_changed of the table of handlers.

use crate::emit_model::Proj;
use crate::settings::{Kind, Row};
use std::fmt::Write;

/// The settings that the application base holds.
#[derive(Clone, Debug)]
pub struct Decl {
    /// The settings of the product.
    pub rows: Vec<Row>,
    /// True when the hold time of the claim's button is a setting too.
    pub claim: bool,
}

/// The entry of the table that a device with settings has.
pub const HOOK: (&str, &str) = (
    "settings_changed",
    "Runs when a setting has a new value, in the store already; optional.",
);

/// Returns the C type of the handle on a setting, and the function of app_c.hpp that makes it.
fn handle(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Flag => ("tpp_fw_flag_setting", "CFlag"),
        Kind::Bytes => ("tpp_fw_bytes_setting", "CBytes"),
        Kind::Unsigned | Kind::Signed => ("tpp_fw_number_setting", "CNumber"),
    }
}

/// Returns the struct NAME_settings of NAME.app.h, or nothing for a project with no settings of its own.
pub fn structs(p: &Proj) -> String {
    let rows = p.settings.as_ref().map_or(&[][..], |s| &s.rows);
    if rows.is_empty() {
        return String::new();
    }
    let n = &p.name;
    let mut o = format!(
        "/** The settings of {n}, by name: the fields of the message Settings. */\ntypedef struct {n}_settings {{\n"
    );
    for r in rows {
        let (ty, _) = handle(r.kind);
        let _ = writeln!(o, "  {ty} {0}; /**< The setting \"{0}\". */", r.name);
    }
    let _ = writeln!(o, "}} {n}_settings;\n");
    o
}

/// Returns the lines of the struct NAME_app.
pub fn members(p: &Proj) -> String {
    let Some(s) = &p.settings else {
        return String::new();
    };
    let mut o = String::new();
    if !s.rows.is_empty() {
        let _ = writeln!(o, "  {}_settings settings; /**< The settings. */", p.name);
    }
    if s.claim {
        o.push_str("  tpp_fw_number_setting claim_hold; /**< How long the button is held to give the claim up, in milliseconds. */\n");
    }
    o
}

/// Returns the lines of the App in C++ that fill the handles.
pub fn fill(p: &Proj) -> String {
    let Some(s) = &p.settings else {
        return String::new();
    };
    let mut o = String::new();
    for r in &s.rows {
        let (_, make) = handle(r.kind);
        let _ = writeln!(
            o,
            "    c_.settings.{0} = tpp::fw::{make}(settings, ::{1}::setting::{0});",
            r.name, p.name
        );
    }
    if s.claim {
        o.push_str("    c_.claim_hold = tpp::fw::CNumber(settings, tpp::fw::kSettingClaimHold);\n");
    }
    o
}
