//! What the device remembers, for a project in C: a handle of tpp/firmware/remembered.h
//! for each value, and three typed functions over it.

use crate::emit_model::Proj;
use crate::remembered::{Type, Value};
use std::fmt::Write;

/// Returns the line that includes the handles, or nothing.
pub fn include(p: &Proj) -> &'static str {
    if p.remembered.is_empty() {
        ""
    } else {
        "#include \"tpp/firmware/remembered.h\"\n"
    }
}

/// Returns the struct NAME_remembered of NAME.app.h, or nothing.
pub fn structs(p: &Proj) -> String {
    if p.remembered.is_empty() {
        return String::new();
    }
    let n = &p.name;
    let mut o = format!(
        "/** What {n} remembers when its power is cut: the fields of the message Remembered. The functions {n}_remembered_* use them. */\ntypedef struct {n}_remembered {{\n"
    );
    for v in &p.remembered {
        let _ = writeln!(
            o,
            "  tpp_fw_remembered {0}; /**< The field \"{0}\". */",
            v.name
        );
    }
    let _ = writeln!(o, "}} {n}_remembered;\n");
    o
}

/// Returns the line of the struct NAME_app.
pub fn member(p: &Proj) -> String {
    if p.remembered.is_empty() {
        return String::new();
    }
    format!(
        "  {}_remembered remembered; /**< What comes back after a power cut. */\n",
        p.name
    )
}

/// Returns the functions of one value.
fn functions_of(n: &str, v: &Value) -> String {
    let (f, handle) = (&v.name, format!("&app->remembered.{}", v.name));
    let (get, keep, get_call, keep_call) = match &v.ty {
        Type::Text(size) => (
            format!("char value[{size}]"),
            "const char *value".to_owned(),
            format!("value, {size}u"),
            format!("tpp_fw_remembered_keep_text({handle}, value)"),
        ),
        Type::Scalar(_) | Type::Named(_) => {
            let ty = match &v.ty {
                Type::Named(t) => t.as_str(),
                Type::Scalar(t) => t,
                Type::Text(_) => "char",
            };
            (
                format!("{ty} *value"),
                format!("const {ty} *value"),
                "value, (uint32_t)sizeof *value".to_owned(),
                format!("tpp_fw_remembered_keep({handle}, value, (uint32_t)sizeof *value)"),
            )
        }
    };
    let long = if matches!(v.ty, Type::Text(_)) {
        " INVALID_ARGUMENT when it is too long: then nothing changes."
    } else {
        ""
    };
    format!(
        "/** Copies the remembered {f} into *value. False, and *value as it was, when there is none. */\nstatic inline bool {n}_remembered_{f}_get(const {n}_app *app, {get}) {{ return tpp_fw_remembered_get({handle}, {get_call}); }}\n/** Remembers {f} from now on. The flash follows once it stood still for 2 s, and at most once in 10 s.{long} 0 when it worked. */\nstatic inline int32_t {n}_remembered_{f}_keep(const {n}_app *app, {keep}) {{ return {keep_call}; }}\n/** Forgets {f}. */\nstatic inline int32_t {n}_remembered_{f}_forget(const {n}_app *app) {{ return tpp_fw_remembered_forget({handle}); }}\n\n"
    )
}

/// Returns the functions of all values, for the place after the struct NAME_app.
pub fn functions(p: &Proj) -> String {
    let all = p.remembered.iter();
    all.map(|v| functions_of(&p.name, v)).collect()
}

/// Returns the lines of the App in C++ that fill the handles.
pub fn fill(p: &Proj) -> String {
    let line = |v: &Value| {
        format!(
            "    c_.remembered.{0} = tpp::fw::CHandle(remembered.{0});\n",
            v.name
        )
    };
    p.remembered.iter().map(line).collect()
}
