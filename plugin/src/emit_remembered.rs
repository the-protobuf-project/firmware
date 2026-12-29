//! The generated half of what the device remembers: the header NAME.remembered.hpp,
//! and the lines that NAME.app.hpp gets for it.

use crate::claim::swap;
use crate::emit_model::Proj;
use crate::remembered::{Type, Value};
use std::fmt::Write;

/// The C++ type of a value.
fn cpp(ty: &Type) -> String {
    match ty {
        Type::Scalar(s @ ("bool" | "float" | "double")) => (*s).into(),
        Type::Scalar(s) => format!("std::{s}"),
        Type::Named(n) => format!("::{n}"),
        Type::Text(size) => format!("char[{size}]"),
    }
}

/// Returns NAME.remembered.hpp: one member for each value, with its key and its shape.
pub fn remembered_hpp(p: &Proj, values: &[Value], head: &str) -> String {
    let (n, g) = (
        &p.name,
        format!("{}_REMEMBERED_HPP_", p.name.to_uppercase()),
    );
    let mut o = format!(
        "{head}\n\n#ifndef {g}\n#define {g}\n\n#include <cstdint>\n\n#include \"{}\"\n#include \"tpp/firmware/remembered.hpp\"\n\nnamespace {n} {{\n\n/// What the device remembers when its power is cut: the fields of the message Remembered. Each has get(value), keep(value) and forget().\n/// A value that was stored for another type is ignored: the last number says what the type looks like.\nstruct RememberedValues {{\n  /// The values in this store.\n  explicit RememberedValues(tpp::fw::Store& store)\n",
        p.source.replace(".proto", ".pb.h")
    );
    for (i, v) in values.iter().enumerate() {
        let _ = writeln!(
            o,
            "      {} {}(store, tpp::fw::kFirstRememberedKey + {}, 0x{:08x}u){}",
            if i == 0 { ':' } else { ' ' },
            v.name,
            v.number,
            v.shape,
            if i + 1 == values.len() { " {}" } else { "," }
        );
    }
    for v in values {
        let _ = writeln!(
            o,
            "  tpp::fw::Remembered<{}> {};  ///< The field \"{}\".",
            cpp(&v.ty),
            v.name,
            v.name
        );
    }
    let _ = write!(o, "}};\n\n}}  // namespace {n}\n\n#endif  // {g}\n");
    o
}

/// Adds the values to the text of NAME.app.hpp, after the claim and the settings. With a claim they count only while the device has a kept owner.
pub fn add(mut text: String, p: &Proj, values: &[Value], claim: bool) -> Result<String, String> {
    let t = &mut text;
    swap(
        t,
        "#include \"tpp/firmware.hpp\"\n",
        &format!(
            "#include \"{}.remembered.hpp\"\n#include \"tpp/firmware.hpp\"\n",
            p.name
        ),
    )?;
    let store = "  tpp::fw::Store store;  ///< Values that survive a restart.\n";
    if !t.contains(store) {
        let parts = "  Parts parts;  ///< The parts, for the owner's methods.\n";
        swap(t, parts, &format!("{parts}{store}"))?;
    }
    swap(
        t,
        store,
        &format!(
            "{store}  ::{}::RememberedValues remembered{{store}};  ///< What comes back after a power cut, by name: remembered.NAME.get(value), .keep(value) and .forget(). It is read before started().\n",
            p.name
        ),
    )?;
    let bound = "    return st ? this->bind_runner(conn, runner) : st;\n";
    let each = |line: &dyn Fn(&str) -> String| -> String {
        values.iter().map(|v| line(&v.name)).collect()
    };
    let load = if claim {
        format!(
            "    claim.on_remembered(tpp::fw::Hook<bool>([this](bool counts) {{  // a factory reset and a claim erase them\n{}    }}));\n{}",
            each(&|n| format!("      remembered.{n}.follow(counts);\n")),
            each(&|n| format!("    remembered.{n}.load(runner, claim.kept());\n"))
        )
    } else {
        each(&|n| format!("    remembered.{n}.load(runner);\n"))
    };
    swap(t, bound, &format!("{load}{bound}"))?;
    Ok(text)
}
