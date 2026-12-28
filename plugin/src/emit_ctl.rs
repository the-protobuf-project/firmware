//! The command-line client of the service, NAME.ctl.cpp: a table of the methods, the
//! fields and the enum values, and a main() that hands it to the library
//! (runtime-cpp, firmware/ctl). The library does everything else, so nothing of
//! one project is in it and no logic is in the generated file.

use crate::emit_model::Proj;
use crate::remembered::Type as Named;
use crate::remembered_shape::Types;
use kiln_abi::irv1;
use std::collections::BTreeSet;
use std::fmt::Write;

/// The last segment of a dotted name.
fn short(n: &str) -> &str {
    n.rsplit('.').next().unwrap_or(n)
}

/// The word of the command line for a method: SwitchLed is switch-led, GetLEDState is get-led-state.
pub fn command(method: &str) -> String {
    let c: Vec<char> = method.chars().collect();
    let mut out = String::new();
    for (i, ch) in c.iter().enumerate() {
        let after_small = i > 0 && !c[i - 1].is_ascii_uppercase();
        let before_small = i > 0 && c.get(i + 1).is_some_and(char::is_ascii_lowercase);
        if ch.is_ascii_uppercase() && (after_small || before_small) {
            out.push('-');
        }
        out.push(if *ch == '_' {
            '-'
        } else {
            ch.to_ascii_lowercase()
        });
    }
    out.replace("--", "-")
}

/// The first sentence of a comment as a C string, without its quotes.
pub fn sentence(comment: &str) -> String {
    let words = comment.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = words.find(". ").map_or(words.len(), |i| i + 1);
    words[..end]
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace("??", "?\\?")
}

/// The kind of a field for the table.
fn kind(ty: &str) -> &'static str {
    match ty {
        "bool" => "Flag",
        "int32" | "sint32" | "sfixed32" | "int64" | "sint64" | "sfixed64" => "Signed",
        "uint32" | "fixed32" | "uint64" | "fixed64" => "Unsigned",
        "float" | "double" => "Real",
        "enum" => "Enum",
        "string" => "Text",
        "bytes" => "Bytes",
        _ => "Message",
    }
}

/// Writes the tables, each after what it needs.
struct Tables<'a> {
    /// The types of the proto.
    types: &'a Types<'a>,
    /// The project.
    proj: &'a Proj,
    /// What is written already, by full name.
    done: BTreeSet<String>,
    /// The text.
    out: String,
}

impl Tables<'_> {
    /// The name of a type in C, and the same without the package.
    fn names(&self, full: &str) -> (String, String) {
        let Named::Named(c) = self.types.c_name(full) else {
            return Default::default();
        };
        let own = c.strip_prefix(&format!("{}_", self.proj.cprefix));
        (c.clone(), own.unwrap_or(&c).to_owned())
    }

    /// Writes an enum, once.
    fn enum_(&mut self, full: &str) -> Result<(), String> {
        let e = self.types.enum_(full)?;
        if self.done.insert(full.into()) {
            let (_, own) = self.names(full);
            let _ = write!(self.out, "constexpr ctl::EnumRow kValues_{own}[] = {{");
            for v in &e.values {
                let _ = write!(self.out, "{{\"{}\", {}}}, ", short(&v.node.name), v.number);
            }
            self.out.truncate(self.out.len() - 2);
            self.out.push_str("};\n");
        }
        Ok(())
    }

    /// The text that a request has in this field by itself: the name of a singleton.
    fn fill(&self, message: &str, field: &str) -> Option<&String> {
        let methods = self.proj.methods.iter();
        let mut of = methods.filter(|m| field == "name" && m.input == message);
        of.find_map(|m| self.proj.singletons.get(&m.output))
    }

    /// Writes a message and everything in it, once.
    fn message(&mut self, full: &str) -> Result<(), String> {
        let m = self.types.message(full)?;
        if !self.done.insert(full.into()) {
            return Ok(());
        }
        let (c, own) = self.names(full);
        let mut rows = String::new();
        for x in &m.fields {
            if x.cardinality == "map" {
                return Err(format!("{} is a map, which Link cannot carry", x.node.name));
            }
            let name = short(&x.node.name);
            let _ = write!(
                rows,
                "    {{{}, \"{name}\", ctl::Type::{}, \"{}\"",
                x.number,
                kind(&x.type_),
                sentence(&x.node.comment)
            );
            if x.type_ == "enum" {
                self.enum_(&x.type_name)?;
                let _ = write!(rows, ", kValues_{}", self.names(&x.type_name).1);
            } else if kind(&x.type_) == "Message" {
                self.message(&x.type_name)?;
                let _ = write!(rows, ", {{}}, &kMessage_{}", self.names(&x.type_name).1);
            } else if let Some(text) = self.fill(short(full), name) {
                let _ = write!(rows, ", {{}}, nullptr, \"{text}\"");
            }
            rows.push_str("},\n");
        }
        let fields = if rows.is_empty() {
            "{}".to_owned()
        } else {
            let _ = write!(
                self.out,
                "constexpr ctl::FieldRow kFields_{own}[] = {{\n{rows}}};\n"
            );
            format!("kFields_{own}")
        };
        let _ = writeln!(
            self.out,
            "constexpr ctl::MessageRow kMessage_{own}{{{c}_fields, sizeof({c}), {fields}}};"
        );
        Ok(())
    }
}

/// Returns NAME.ctl.cpp for the service of the file.
pub fn ctl_cpp(p: &Proj, file: &irv1::File, head: &str) -> Result<String, String> {
    let types = Types::new(file);
    let service = &file.services[0]; // emit_model::project has checked that there is one
    let mut t = Tables {
        types: &types,
        proj: p,
        done: BTreeSet::new(),
        out: String::new(),
    };
    let mut methods = String::new();
    for m in &service.methods {
        t.message(&m.input)?;
        t.message(&m.output)?;
        let kind = match (m.client_streaming, m.server_streaming) {
            (false, false) => "Unary",
            (false, true) => "ReplyStream",
            (true, false) => "RequestStream",
            (true, true) => "BothStreams",
        };
        let name = short(&m.node.name);
        let _ = writeln!(
            methods,
            "    {{\"{}\", \"{name}\", ctl::Kind::{kind}, \"{}\", kMessage_{}, kMessage_{},\n     [](const void* service, ctl::Flight& flight) {{ return flight.Start(static_cast<const Service*>(service)->{name}()); }}}},",
            command(name),
            sentence(&m.node.comment),
            t.names(&m.input).1,
            t.names(&m.output).1
        );
    }
    let (name, ns, svc, size) = (&p.name, &p.ns, &p.service, p.max_message);
    let host_header = p.service_header.replace(".service.hpp", "Host.service.hpp");
    Ok(format!(
        "{head}\n\n// {name}_ctl: the methods of {svc} from the command line of a computer: {name}_ctl PORT COMMAND --field value. \"{name}_ctl help\" lists them.\n#include \"{name}.codec.hpp\"\n#include \"{host_header}\"\n#include \"tpp/ctl/ctl.hpp\"\n\nnamespace {{\nnamespace ctl = tpp::ctl;\nnamespace table = {name}_host_table;\nusing Service = {ns}::host_link::{svc};\n\n/// The sizes of the link of the computer.\nconstexpr tpp::link::Limits kLimits{{.max_packet = {size}, .mtu = {size}, .channels = table::kChannelsNeeded, .max_message = table::kMaxMessage, .rx_slots = 2, .tx_slots = 2,\n                                    .max_calls = 2, .handlers = table::kRetired.size(), .stream = true, .stream_window = table::kStreamWindowNeeded > 0 ? 4 : 0}};\n\n// The messages and their fields.\n{}\n/// The commands.\nconst ctl::MethodRow kMethods[] = {{\n{methods}}};\n}}  // namespace\n\n/// Runs one command line.\nint main(int argc, char** argv) {{\n  const tpp::link::Config config{{.names = table::kNames, .schema_digest = table::kSchemaDigest, .codecs = {{tpp::link::Codec::Protobuf}}}};\n  return ctl::Main<Service, kLimits>(argc, argv, {{\"{name}_ctl\", \"{}\", kMethods}}, config);\n}}\n",
        t.out,
        sentence(&service.node.comment)
    ))
}
