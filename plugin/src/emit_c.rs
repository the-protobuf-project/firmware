//! The two files of a project in C (firmware.yaml, `language: c`): NAME.app.h, which the
//! owner's C file includes, and app.hpp, the App that gives the C handlers to the
//! same application base, runner and entries as a project in C++.

use crate::emit::base;
use crate::emit_c_parts::{events, members};
use crate::emit_c_remembered;
use crate::emit_c_settings;
use crate::emit_model::{Method, Proj};
use crate::names_words::C_WORDS;
use std::fmt::Write;

/// The members that the table of handlers has beside the methods, with their words.
const HOOKS: &[(&str, &str)] = &[
    ("started", "Runs once when the parts are started; optional."),
    ("link_up", "Runs when a computer has connected; optional."),
    ("link_lost", "Runs when the connection was lost; optional."),
];

/// The optional members of the table of this project beside the methods and the events of the buttons.
fn hooks(p: &Proj) -> Vec<(&'static str, &'static str)> {
    let settings = p.settings.as_ref().map(|_| emit_c_settings::HOOK);
    HOOKS.iter().copied().chain(settings).collect()
}

/// Returns a method name as a C name: SwitchLed gives switch_led, GetLEDState gives
/// get_led_state, and Switch gives switch_ because switch is a word of C. The header is read by C++ too,
/// so Delete gives delete_. (main is a name like any other for a member.)
pub fn snake(name: &str) -> String {
    let c: Vec<char> = name.chars().collect();
    let mut o = String::new();
    for (i, &x) in c.iter().enumerate() {
        let after_small = i > 0 && !c[i - 1].is_ascii_uppercase() && c[i - 1] != '_';
        let ends_capitals = i > 0
            && c[i - 1].is_ascii_uppercase()
            && c.get(i + 1).is_some_and(char::is_ascii_lowercase);
        if x.is_ascii_uppercase() && (after_small || ends_capitals) {
            o.push('_');
        }
        o.push(x.to_ascii_lowercase());
    }
    if o != "main" && C_WORDS.contains(&o.as_str()) {
        o.push('_');
    }
    o
}

/// Refuses what the C table of handlers cannot say: two members of one name.
fn check(p: &Proj) -> Result<(), String> {
    let mut seen: Vec<String> = hooks(p).iter().map(|h| h.0.to_owned()).collect();
    for m in &p.methods {
        let n = snake(&m.name);
        if seen.contains(&n) {
            return Err(format!(
                "{}: the method {} is `{n}` in C, and the table of handlers has that name already. Rename the method, or use `language: cpp`.",
                p.source, m.name
            ));
        }
        seen.push(n);
    }
    for e in events(p) {
        if seen.contains(&e.name) {
            return Err(format!(
                "{}: wiring.{}: the button's event is `{}` in the table of handlers, and a method of {} has that name in C. Rename the part or the method.",
                e.part.at, e.part.name, e.name, p.source
            ));
        }
    }
    Ok(())
}

/// Returns the parameters of a handler after the application.
fn args(p: &Proj, m: &Method) -> String {
    format!(
        "const {c}_{} *request, {c}_{} *reply",
        m.input,
        m.output,
        c = p.cprefix
    )
}

/// Returns NAME.app.h: C11, the application with its parts, and the table of handlers.
pub fn app_h(p: &Proj, head: &str) -> Result<String, String> {
    check(p)?;
    let n = &p.name;
    let g = format!("{}_APP_H_", n.to_uppercase());
    let mut o = format!(
        "{head}\n\n/* The application of {n} for an owner who writes C11. The owner's file includes this header and defines {n}_app_handlers. */\n#ifndef {g}\n#define {g}\n\n#include \"{}\"\n#include \"tpp/firmware/app.h\"\n{}\n#ifdef __cplusplus\nextern \"C\" {{\n#endif\n\n",
        p.source.replace(".proto", ".pb.h"),
        emit_c_remembered::include(p)
    );
    if !p.parts.is_empty() {
        let _ = writeln!(
            o,
            "/** The parts of {n}, as the wiring file wires them. */\ntypedef struct {n}_parts {{"
        );
        o.push_str(&members(p)?);
        let _ = writeln!(o, "}} {n}_parts;\n");
    }
    o.push_str(&emit_c_settings::structs(p));
    o.push_str(&emit_c_remembered::structs(p));
    let _ = writeln!(
        o,
        "/** The application, given to every handler. There is one, and it lives as long as the program. */\ntypedef struct {n}_app {{"
    );
    if !p.parts.is_empty() {
        let _ = writeln!(o, "  {n}_parts parts; /**< The parts. */");
    }
    o.push_str(&emit_c_settings::members(p));
    o.push_str(&emit_c_remembered::member(p));
    let _ = writeln!(
        o,
        "  tpp_fw_runner *runner; /**< The runner, for alarms and posted records. */\n}} {n}_app;\n"
    );
    o.push_str(&emit_c_remembered::functions(p));
    let more = if events(p).is_empty() && p.settings.is_none() {
        "three optional ones"
    } else if p.settings.is_none() {
        "optional ones for the life of the device and for each button"
    } else {
        "optional ones for the life of the device, for its settings and for each button"
    };
    let _ = writeln!(
        o,
        "/**\n * What the owner writes: one function for each method of {}, and {more}. A method that is left out is answered \"not implemented\".\n * A method fills *reply and returns 0, or it returns a status (TPP_LINK_STATUS_*, 1 to 16) and *reply is not sent.\n */\ntypedef struct {n}_handlers {{",
        p.service
    );
    for m in &p.methods {
        let _ = writeln!(
            o,
            "  int32_t (*{})({n}_app *app, {}); /**< Answers {}. */",
            snake(&m.name),
            args(p, m),
            m.name
        );
    }
    for (h, what) in hooks(p) {
        let _ = writeln!(o, "  void (*{h})({n}_app *app); /**< {what} */");
    }
    for e in events(p) {
        let _ = writeln!(o, "  void (*{})({n}_app *app); /**< {} */", e.name, e.what);
    }
    let _ = write!(
        o,
        "}} {n}_handlers;\n\n/** The owner's handlers: the owner's C file defines this table. */\nextern const {n}_handlers {n}_app_handlers;\n\n#ifdef __cplusplus\n}} /* extern \"C\" */\n#endif\n\n#endif /* {g} */\n"
    );
    Ok(o)
}

/// Returns app.hpp, the file that the entries and the tests include: the owner's own
/// one in a project in C++, and this one in a project in C.
pub fn app_hpp(p: &Proj, head: &str) -> String {
    let (n, ns, b) = (&p.name, &p.ns, base(p));
    let g = format!("{}_C_APP_HPP_", n.to_uppercase());
    let (reach, pass) = if p.device {
        (crate::emit_device::reach_param(p), ", reach")
    } else {
        (String::new(), "")
    };
    let fill: Vec<String> = p
        .parts
        .iter()
        .map(|x| format!("    c_.parts.{0} = tpp::fw::CHandle(parts.{0});\n", x.name))
        .collect();
    let mut o = format!(
        "{head}\n\n// The App of a project in C: it gives each call to the owner's table {n}_app_handlers ({n}.app.h). All behaviour is in {n}.app.hpp and the library,\n// as for a project in C++.\n#ifndef {g}\n#define {g}\n\n#include \"{n}.app.h\"\n#include \"{n}.app.hpp\"\n#include \"tpp/firmware/app_c.hpp\"\n\n/// The application: the base of {n} over the owner's C functions.\nstruct App : {ns}::{b}<App> {{\n  /// Makes the C handles on the parts{}.\n  App() {{\n{}{}{}  }}\n  App(const App&) = delete;             ///< Not copyable: the C handles point into it.\n  App& operator=(const App&) = delete;  ///< Not assignable.\n\n  /// Gives the C side the runner, then serves the methods.\n  tpp::link::Status bind(tpp::link::Connection conn, tpp::fw::Runner& runner{reach}) {{\n    c_.runner = tpp::fw::CHandle(runner);\n    return {b}::bind(conn, runner{pass});\n  }}\n",
        if p.settings.is_some() {
            " and the settings"
        } else {
            ""
        },
        fill.concat(),
        emit_c_settings::fill(p),
        emit_c_remembered::fill(p)
    );
    for m in &p.methods {
        let (name, c) = (&m.name, snake(&m.name));
        let _ = write!(
            o,
            "\n  /// True when the owner wrote {c}; a method without it is not served.\n  static bool has_{name}() {{ return {n}_app_handlers.{c} != nullptr; }}\n  /// Answers {name} with {c}.\n  tpp::link::Rpc {name}(const {ns}::{}& request, {ns}::{}& reply) {{ return tpp::fw::RpcOf({n}_app_handlers.{c}(&c_, &request, &reply)); }}\n",
            m.input, m.output
        );
    }
    let named = hooks(p).into_iter().map(|h| h.0.to_owned());
    for h in named.chain(events(p).into_iter().map(|e| e.name)) {
        let _ = write!(
            o,
            "\n  /// Calls {h} of the owner, if there is one.\n  void {h}() {{\n    if ({n}_app_handlers.{h} != nullptr) {n}_app_handlers.{h}(&c_);\n  }}\n"
        );
    }
    let _ = write!(
        o,
        "\n private:\n  {n}_app c_{{}};  ///< What the owner's functions get.\n}};\n\n#endif  // {g}\n"
    );
    o
}
