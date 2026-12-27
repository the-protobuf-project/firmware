//! The generated half of the settings: the header NAME.settings.hpp with the table of
//! the rows, and the lines that NAME.app.hpp gets for them.

use crate::claim::swap;
use crate::emit_model::Proj;
use crate::settings::{Kind, Row};
use std::fmt::Write;

/// Returns NAME.settings.hpp: the number of each setting by name, and the table.
pub fn settings_hpp(name: &str, rows: &[Row], head: &str) -> String {
    let g = format!("{}_SETTINGS_HPP_", name.to_uppercase());
    let mut o = format!(
        "{head}\n\n#ifndef {g}\n#define {g}\n\n#include <cstdint>\n\n#include \"tpp/firmware/settings.hpp\"\n\nnamespace {name} {{\n\n/// The numbers of the settings, by name: settings.number(setting::NAME) is the value that holds now.\nnamespace setting {{\n"
    );
    for r in rows {
        let _ = writeln!(
            o,
            "inline constexpr std::int32_t {} = {};  ///< {}.",
            r.name,
            r.number,
            meaning(r)
        );
    }
    let _ = write!(
        o,
        "}}  // namespace setting\n\n/// The settings: number, type, secret or not, the smallest and the largest value (of bytes: length), the default.\ninline constexpr tpp::fw::SettingRow kSettings[] = {{\n"
    );
    for r in rows {
        let _ = writeln!(
            o,
            "    {{setting::{}, tpp::fw::SettingKind::{:?}, {}, {}, {}, {}}},",
            r.name,
            r.kind,
            r.secret,
            literal(r.min),
            literal(r.max),
            literal(r.default)
        );
    }
    let _ = write!(o, "}};\n\n}}  // namespace {name}\n\n#endif  // {g}\n");
    o
}

/// What a setting is, for the reader of the header.
fn meaning(r: &Row) -> String {
    let what = match r.kind {
        Kind::Flag => "Yes or no".into(),
        Kind::Bytes => format!("{} to {} bytes", r.min, r.max),
        _ => format!("A number, {} to {}", r.min, r.max),
    };
    what + if r.secret { ", secret" } else { "" }
}

/// A number as C++ writes it: the smallest int32 has no literal of its own.
fn literal(n: i64) -> String {
    if n == i64::from(i32::MIN) {
        "INT32_MIN".into()
    } else {
        n.to_string()
    }
}

/// Adds the settings to the text of NAME.app.hpp, after the claim when claim is true. With no rows
/// the only setting is the hold time of the claim.
pub fn add(mut text: String, p: &Proj, rows: &[Row], claim: bool) -> Result<String, String> {
    let t = &mut text;
    let (header, table) = if rows.is_empty() {
        ("tpp/firmware/settings.hpp".to_owned(), String::new())
    } else {
        (
            format!("{}.settings.hpp", p.name),
            format!(", ::{}::kSettings", p.name),
        )
    };
    swap(
        t,
        "#include \"tpp/firmware.hpp\"\n",
        &format!("#include \"{header}\"\n#include \"tpp/firmware.hpp\"\n"),
    )?;
    if !claim {
        let parts = "  Parts parts;  ///< The parts, for the owner's methods.\n";
        swap(
            t,
            parts,
            &format!("{parts}  tpp::fw::Store store;  ///< Values that survive a restart.\n"),
        )?;
    }
    let device = ";  ///< The standard service of the device; device.log is the log.\n";
    swap(
        t,
        device,
        &format!(
            "{device}  tpp::fw::Settings settings{{store{table}}};  ///< The settings that a host can read and write, kept in the store. The App may have settings_changed().\n"
        ),
    )?;
    let wired = "    return st;\n  }\n";
    let hold = if claim {
        "    settings.claim_by(claim);\n"
    } else {
        ""
    };
    swap(
        t,
        wired,
        &format!(
            "{hold}    settings.on_change(tpp::fw::Hook<std::int32_t>([this](std::int32_t) {{\n      (void)this;  // unused when the App has no settings_changed()\n      if constexpr (requires(App& a) {{ a.settings_changed(); }}) {{ if (this->serving()) static_cast<App*>(this)->settings_changed(); }}\n    }}));\n    device.settings_by(settings);\n{wired}"
        ),
    )?;
    Ok(text)
}
