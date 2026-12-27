//! The application base (NAME.app.hpp) and the codec header (NAME.codec.hpp),
//! written from a [`Proj`]. The entries are in emit_entry.rs.

use crate::emit_device;
use crate::emit_model::{Method, Proj};
use crate::model::Language;
use std::fmt::Write;

/// The include guard of a file.
fn guard(p: &Proj, what: &str) -> String {
    format!("{}_{what}_HPP_", p.name.to_uppercase())
}

/// The name of the base class: blink gives BlinkApp.
pub fn base(p: &Proj) -> String {
    let mut c = p.name.chars();
    c.next().map_or(String::new(), |f| {
        format!("{}{}App", f.to_uppercase(), c.as_str())
    })
}

/// Returns NAME.codec.hpp: the aliases of the messages, Link's service header, the codecs.
pub fn codec(p: &Proj, head: &str) -> String {
    let g = guard(p, "CODEC");
    let mut o = format!(
        "{head}\n\n#ifndef {g}\n#define {g}\n\n#include <cstdint>\n\n#include \"{}\"\n#include \"tpp/link/nanopb.hpp\"\n\nnamespace {} {{\n",
        p.source.replace(".proto", ".pb.h"),
        p.ns
    );
    for m in &p.messages {
        let _ = writeln!(
            o,
            "using {m} = ::{}_{m};  ///< The message {m}, as nanopb made it.",
            p.cprefix
        );
    }
    let _ = write!(
        o,
        "}}  // namespace {}\n\n#include \"{}\"  // Link's output, role=device; its bounds are used below\n",
        p.ns, p.service_header
    );
    for m in &p.used {
        let _ = write!(
            o,
            "\n/// The codec of {m}.\nTPP_LINK_NANOPB_CODEC_FOR({}::{m}, {}_{m}, {}::link::k{m}MaxSize);\n",
            p.ns, p.cprefix, p.ns
        );
    }
    let _ = write!(o, "\n#endif  // {g}\n");
    o
}

/// Returns the code that serves one method.
fn serve(p: &Proj, m: &Method) -> String {
    let (i, o, n) = (&m.input, &m.output, &m.name);
    let single = p.singletons.get(o);
    let fill = single.map_or(String::new(), |s| format!("          std::memcpy(l.name, \"{s}\", {});  // the name of the singleton, filled in for the owner\n", s.len() + 1));
    // In C the owner's table says which methods there are, so the base asks the App (emit_c.rs).
    let has = if p.language == Language::C {
        format!(" && app->has_{n}()")
    } else {
        String::new()
    };
    let call = if single.is_some() && p.named.contains(i) {
        format!("Is{o}(q.name) ? app->{n}(q, l) : tpp::link::Rpc::InvalidArgument")
    } else {
        format!("app->{n}(q, l)")
    };
    format!(
        "    if constexpr (requires(App& a, const {i}& q, {o}& l) {{ a.{n}(q, l); }}) {{\n      if (st{has}) st = service.{n}().Serve([app](const {i}& q, tpp::link::Reply<{o}> reply) -> tpp::link::Status {{\n        {o} out = {}_{o}_init_zero;\n        return app->answer(reply, out, [&]({o}& l) {{\n{fill}          return {call};\n        }});\n      }});\n    }}\n",
        p.cprefix
    )
}

/// Returns the storage, the configuration of the link and the start of the struct of the parts.
pub(crate) fn shared(p: &Proj) -> String {
    let name = &p.name;
    let mut o = String::new();
    let _ = write!(
        o,
        "/// The memory of the link of the device: no heap.\nusing Store = tpp::link::Storage<kLimits>;\n\n/// What Link needs to know about this side: the names, the schema digest and the protobuf codec of the payloads.\ninline tpp::link::Config LinkConfig() {{\n  return tpp::link::Config{{.names = {name}_table::kNames, .schema_digest = {name}_table::kSchemaDigest, .codecs = {{tpp::link::Codec::Protobuf}}}};\n}}\n\n/// The parts of {name}, as the wiring file wires them.\nstruct Parts {{\n"
    );
    for x in &p.parts {
        let _ = writeln!(
            o,
            "  {} {}{{::{name}::kWiring[{}]{}}};  ///< The part \"{}\".",
            x.ty, x.name, x.row, x.args, x.name
        );
    }
    o
}

/// Returns the member function wire().
pub(crate) fn wire(p: &Proj) -> String {
    let name = &p.name;
    let mut o = format!(
        "  /// Gives the runner the wiring table and the parts. Needs no link. Ok, or why not.\n  tpp::link::Status wire(tpp::fw::Runner& runner) {{\n    tpp::link::Status st = runner.wire(std::span<const tpp::fw::Wire>{{::{name}::kWiring, ::{name}::kWiringCount}});\n"
    );
    for x in &p.parts {
        let _ = writeln!(o, "    if (st) st = runner.add(parts.{});", x.name);
    }
    o.push_str("    return st;\n  }\n");
    o
}

/// Returns NAME.app.hpp: the limits, the storage, the parts, the base class with wire() and bind().
pub fn app(p: &Proj, head: &str) -> String {
    let (g, ns, name, svc, cap) = (guard(p, "APP"), &p.ns, &p.name, &p.service, base(p));
    let device = if p.device {
        format!("#include \"{name}.device.hpp\"\n")
    } else {
        String::new()
    };
    let mut o = format!(
        "{head}\n\n#ifndef {g}\n#define {g}\n\n#include <cstring>\n#include <span>\n#include <string_view>\n\n#include \"{name}.codec.hpp\"\n{device}#include \"{name}.wiring.hpp\"\n#include \"tpp/firmware.hpp\"\n\nnamespace {ns} {{\n\n"
    );
    let n = p.methods.len();
    let retired = if p.retired {
        format!(" + {name}_table::kRetired.size()")
    } else {
        String::new()
    };
    let sizes = format!(
        "/// The sizes of the link of the device, from the numbers Link generated for the service {svc}. The link is a serial line: a byte stream.\ninline constexpr tpp::link::Limits kLimits{{.max_packet = {m}, .mtu = {m}, .channels = {name}_table::kChannelsNeeded, .max_message = link::{svc}::kMaxMessage,\n                                           .rx_slots = 1, .tx_slots = 1, .max_calls = {n}, .handlers = link::{svc}::kHandlersNeeded{retired}, .stream = true,\n                                           .stream_window = 0, .parked = {n}}};\nstatic_assert(link::{svc}::Fits(kLimits), \"the limits must fit the service\");\n\n",
        m = p.max_message
    );
    o.push_str(&if p.device {
        emit_device::limits(p)
    } else {
        sizes
    });
    o.push_str(&shared(p));
    let _ = write!(
        o,
        "}};\n\n/// The base of the owner's App.\ntemplate <class App>\nclass {cap} : public tpp::fw::AppBase<App> {{\n public:\n  Parts parts;  ///< The parts, for the owner's methods.\n"
    );
    if p.device {
        o.push_str(&emit_device::members(p));
    }
    o.push('\n');
    o.push_str(&wire(p));
    let reach = if p.device {
        emit_device::reach_param(p)
    } else {
        String::new()
    };
    let _ = write!(
        o,
        "\n  /// Serves each method the App has, over conn. A method that App lacks is answered \"not implemented\" by Link. Ok, or why not.\n  tpp::link::Status bind(tpp::link::Connection conn, tpp::fw::Runner& runner{reach}) {{\n    const link::{svc} service = link::{svc}::Use(conn, link::{svc}::Codecs{{}});\n    tpp::link::Status st = service.status();\n    App* app = static_cast<App*>(this);\n"
    );
    for m in &p.methods {
        o.push_str(&serve(p, m));
    }
    o.push_str(&crate::emit_parts::watches(p));
    if p.device {
        o.push_str("    if (st) st = this->device.bind(conn, runner, reach);\n");
    }
    o.push_str("    return st ? this->bind_runner(conn, runner) : st;\n  }\n");
    let singles: Vec<_> = p
        .singletons
        .iter()
        .filter(|(k, _)| {
            p.methods
                .iter()
                .any(|m| &m.output == *k && p.named.contains(&m.input))
        })
        .collect();
    if !singles.is_empty() {
        o.push_str("\n private:\n");
    }
    for (k, s) in singles {
        let _ = writeln!(
            o,
            "  /// True when name is the one name of the singleton: \"{s}\".\n  static bool Is{k}(const char* name) {{ return std::strcmp(name, \"{s}\") == 0; }}"
        );
    }
    let _ = write!(o, "}};\n\n}}  // namespace {ns}\n\n#endif  // {g}\n");
    o
}
