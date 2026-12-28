//! The types behind the message Remembered: which ones have a bound, and the number
//! of the shape of a type. A device stores that number beside the value, so bytes
//! that a firmware with another type wrote are never read as this one.

use crate::remembered::Type;
use crate::settings_rules::{Item, items};
use kiln_abi::irv1;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// The messages and enums of one proto file, by full name.
pub(crate) struct Types<'a> {
    /// The package.
    package: &'a str,
    /// Every message, the nested ones too.
    messages: BTreeMap<&'a str, &'a irv1::Message>,
    /// Every enum.
    enums: BTreeMap<&'a str, &'a irv1::Enum>,
    /// The messages that a method carries: Link gives each of their strings and lists a bound.
    carried: BTreeSet<&'a str>,
}

impl<'a> Types<'a> {
    /// Reads the file.
    pub fn new(file: &'a irv1::File) -> Self {
        let mut t = Types {
            package: &file.package,
            messages: BTreeMap::new(),
            enums: file.enums.iter().map(|e| (&*e.node.name, e)).collect(),
            carried: BTreeSet::new(),
        };
        let mut open: Vec<&irv1::Message> = file.messages.iter().collect();
        while let Some(m) = open.pop() {
            t.enums.extend(m.enums.iter().map(|e| (&*e.node.name, e)));
            open.extend(&m.messages);
            t.messages.insert(&m.node.name, m);
        }
        let methods = file.services.iter().flat_map(|s| &s.methods);
        let mut open: Vec<&str> = methods.flat_map(|m| [&*m.input, &*m.output]).collect();
        while let Some(name) = open.pop() {
            if t.carried.insert(name)
                && let Some(m) = t.messages.get(name)
            {
                let inner = m.fields.iter().filter(|x| x.type_ == "message");
                open.extend(inner.map(|x| &*x.type_name));
            }
        }
        t
    }

    /// The name that nanopb gives a type of this file.
    pub fn c_name(&self, full: &str) -> Type {
        let own = full
            .strip_prefix(self.package)
            .unwrap_or(full)
            .trim_start_matches('.');
        Type::Named(format!("{}_{own}", self.package).replace('.', "_"))
    }

    /// The message of this name.
    pub fn message(&self, name: &str) -> Result<&'a irv1::Message, String> {
        let found = self.messages.get(name).copied();
        found.ok_or_else(|| format!("its type {name} must be in the same file"))
    }

    /// The enum of this name.
    pub fn enum_(&self, name: &str) -> Result<&irv1::Enum, String> {
        let found = self.enums.get(name).copied();
        found.ok_or_else(|| format!("its type {name} must be in the same file"))
    }

    /// True when the field is in a oneof that a person wrote: protobuf makes one named `_NAME` for each `optional` field.
    pub fn in_choice(&self, x: &irv1::Field) -> bool {
        let name = x.node.name.rsplit('.').next().unwrap_or_default();
        !x.oneof.is_empty() && x.oneof != format!("_{name}")
    }

    /// Ok when a value of the message is plain bytes of a fixed size, with everything that is in it.
    pub fn bounded(&self, name: &str) -> Result<(), String> {
        self.bounded_in(name, &mut Vec::new())
    }

    /// The same inside the messages of path.
    fn bounded_in(&self, name: &str, path: &mut Vec<String>) -> Result<(), String> {
        let m = self.message(name)?;
        if path.iter().any(|p| p == name) {
            return Err(format!("the message {name} contains itself"));
        }
        path.push(name.into());
        for x in &m.fields {
            let long = matches!(x.type_.as_str(), "string" | "bytes")
                || matches!(x.cardinality.as_str(), "repeated" | "map");
            if long && !self.carried.contains(name) {
                return Err(format!(
                    "{} has no fixed size, because no method carries the message {name}: Link gives a bound only to what it carries. Use a message that a method takes or gives",
                    x.node.name
                ));
            }
            if x.cardinality == "map" {
                return Err(format!(
                    "{} is a map, which cannot be remembered",
                    x.node.name
                ));
            }
            match x.type_.as_str() {
                "message" => self.bounded_in(&x.type_name, path)?,
                "enum" => drop(self.enum_(&x.type_name)?),
                _ => {}
            }
        }
        path.pop();
        Ok(())
    }

    /// Writes what the type of a field is: everything that changes the meaning of its bytes, and no name.
    fn describe(&self, x: &irv1::Field, out: &mut String) {
        let choice = if self.in_choice(x) { &*x.oneof } else { "" };
        let _ = write!(out, "{} {} {choice}", x.type_, x.cardinality);
        let rules = x.node.options.iter();
        for o in rules.filter(|o| o.name.starts_with("buf.validate.")) {
            let _ = write!(out, " {:?}", o.value);
        }
        if let Some(e) = self.enums.get(&*x.type_name) {
            let numbers: BTreeSet<_> = e.values.iter().map(|v| v.number).collect();
            let _ = write!(out, " {numbers:?}");
        }
        if let Some(m) = self.messages.get(&*x.type_name) {
            let mut fields: Vec<_> = m.fields.iter().collect();
            fields.sort_by_key(|f| f.number);
            out.push('{');
            for f in fields {
                let _ = write!(out, "{}:", f.number);
                self.describe(f, out);
                out.push(';');
            }
            out.push('}');
        }
    }
}

/// The largest number of bytes of a string, from its rules max_bytes or len_bytes.
pub(crate) fn max_bytes(x: &irv1::Field) -> Option<i64> {
    let options = x.node.options.iter();
    let mut found = None;
    for o in options.filter(|o| o.name == "buf.validate.field") {
        for rule in items(&o.value)? {
            if let Item::Bytes(14, text) = rule {
                for r in items(text)? {
                    if let Item::Number(5 | 20, n) = r {
                        found = Some(n);
                    }
                }
            }
        }
    }
    found
}

/// The number of the shape of a field whose type is bounded: FNV-1a over its description.
pub(crate) fn shape(x: &irv1::Field, types: &Types) -> u32 {
    let mut text = String::new();
    types.describe(x, &mut text);
    text.bytes().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}
