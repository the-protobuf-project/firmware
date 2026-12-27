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
    o.push_str("};\n\n");
    o.push_str(&next(rows));
    let _ = write!(o, "\n}}  // namespace {name}\n\n#endif  // {g}\n");
    o
}

/// The struct that settings_allowed(next) of the App gets, and the function that fills it.
fn next(rows: &[Row]) -> String {
    let mut o = String::from(
        "/// All settings by name, as they would be after a change: what settings_allowed(next) of the App is asked about.\nstruct Settings {\n",
    );
    let mut fill = String::new();
    for r in rows {
        let n = &r.name;
        let (kind, value) = match r.kind {
            Kind::Flag => ("bool", format!("next.number(setting::{n}) != 0")),
            Kind::Unsigned => ("std::int64_t", format!("next.number(setting::{n})")),
            Kind::Signed => (
                "std::int32_t",
                format!("static_cast<std::int32_t>(next.number(setting::{n}))"),
            ),
            Kind::Bytes => ("tpp::fw::SettingValue", format!("next.value(setting::{n})")),
        };
        let how = if r.kind == Kind::Bytes {
            ": bytes, and size for how many"
        } else {
            ""
        };
        let _ = writeln!(o, "  {kind} {n}{{}};  ///< {}{how}.", meaning(r));
        let _ = writeln!(fill, "  all.{n} = {value};");
    }
    let _ = write!(
        o,
        "}};\n/// Fills the struct from the library's view of the same settings.\ninline Settings SettingsOf(const tpp::fw::NextSettings& next) {{\n  Settings all;\n{fill}  return all;\n}}\n"
    );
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
            "{device}  tpp::fw::Settings settings{{store{table}}};  ///< The settings that a host can read and write, kept in the store. The App may have settings_changed() and settings_allowed(next).\n"
        ),
    )?;
    let wired = "    return st;\n  }\n";
    let hold = if claim {
        "    settings.claim_by(claim);\n"
    } else {
        ""
    };
    let ask = if rows.is_empty() {
        String::new()
    } else {
        let n = &p.name;
        format!(
            "    if constexpr (requires(App& a, const ::{n}::Settings& s) {{ a.settings_allowed(s); }}) {{\n      settings.allow_by([](void* app, const tpp::fw::NextSettings& next) -> bool {{ return static_cast<App*>(app)->settings_allowed(::{n}::SettingsOf(next)); }}, static_cast<App*>(this));\n    }}\n"
        )
    };
    swap(
        t,
        wired,
        &format!(
            "{hold}    settings.on_change(tpp::fw::Hook<std::int32_t>([this, &runner](std::int32_t) {{\n      (void)this, (void)runner;  // unused when the App has no settings_changed()\n      if constexpr (requires(App& a) {{ a.settings_changed(); }}) {{ if (tpp::fw::AppRuns(runner.life())) static_cast<App*>(this)->settings_changed(); }}\n    }}));\n{ask}    device.settings_by(settings);\n{wired}"
        ),
    )?;
    Ok(text)
}
