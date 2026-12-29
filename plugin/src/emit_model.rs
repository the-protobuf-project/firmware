//! What the four application files need to know, read from kiln's graph of
//! the project's proto file, from Link's contract and from the wiring. Nothing
//! of one project is written here.

use crate::model::{Language, Wiring};
use kiln_abi::irv1;
use std::collections::{BTreeMap, BTreeSet};

/// One method of the service.
pub struct Method {
    /// The name of the method, as the proto has it (GetLed).
    pub name: String,
    /// The short name of the request message.
    pub input: String,
    /// The short name of the reply message.
    pub output: String,
}

/// One part that the app base holds.
pub struct PartDecl {
    /// The C++ type: tpp::fw::Led, tpp::fw::RgbLed or tpp::fw::Button.
    pub ty: &'static str,
    /// The member name.
    pub name: String,
    /// The file and the line of the part, for a message.
    pub at: String,
    /// The index of its row in kWiring.
    pub row: usize,
    /// What follows the wiring row in the constructor, such as `, tpp::fw::Button::Pull::Up, 30`; empty for most parts.
    pub args: String,
    /// True for a button: bind() watches it and calls the application's NAME_pressed() and NAME_released().
    pub button: bool,
}

/// The project, as the generated files see it.
#[derive(Default)]
pub struct Proj {
    /// The project name (firmware.yaml): the namespace of the wiring and the file stem.
    pub name: String,
    /// The proto file, as protoc names it.
    pub source: String,
    /// The C++ namespace of the messages (blink::v1).
    pub ns: String,
    /// The C prefix nanopb gives the messages (blink_v1).
    pub cprefix: String,
    /// The name of the service.
    pub service: String,
    /// The path of Link's service header.
    pub service_header: String,
    /// The methods.
    pub methods: Vec<Method>,
    /// Every top-level message of the file, in order.
    pub messages: Vec<String>,
    /// The messages that a method takes or gives, in order.
    pub used: Vec<String>,
    /// Singleton resources: message name to the pattern (a pattern with no variable).
    pub singletons: BTreeMap<String, String>,
    /// The messages that have a field "name".
    pub named: BTreeSet<String>,
    /// The largest payload of the whole link (the contract's max_message).
    pub max_message: u32,
    /// True when link.lock has removed ids: Link takes one handler entry for each.
    pub retired: bool,
    /// The parts.
    pub parts: Vec<PartDecl>,
    /// The settings, when the device has any (emit_run.rs fills it).
    pub settings: Option<crate::emit_c_settings::Decl>,
    /// What the device remembers over a power cut (emit_run.rs fills it).
    pub remembered: Vec<crate::remembered::Value>,
    /// The language of the owner's code.
    pub language: Language,
    /// True when the device answers the standard service (device_service: true).
    pub device: bool,
    /// True when Link runs over the chip's own USB socket (transports: [usb]).
    pub usb: bool,
    /// How phones see the device, when Link runs over Bluetooth (transports: [bluetooth]).
    pub bluetooth: Option<crate::bluetooth::Name>,
}

/// The last segment of a dotted name.
fn short(n: &str) -> String {
    n.rsplit('.').next().unwrap_or(n).to_owned()
}

/// The C++ member name of a part.
pub fn ident(s: &str) -> String {
    s.replace(|c: char| !c.is_ascii_alphanumeric(), "_")
}

/// Reads the first number after `"key":` in the contract text.
fn number(text: &str, key: &str) -> Option<u32> {
    let rest = text.split(&format!("\"{key}\":")).nth(1)?;
    rest.trim_start()
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

/// What every project has: the name, the parts, the transport and the largest payload.
fn common(contract: &str, w: &Wiring) -> Result<Proj, String> {
    Ok(Proj {
        name: w.name.clone(),
        max_message: number(contract, "max_message").ok_or("the contract has no max_message")?,
        parts: crate::emit_parts::decls(w),
        usb: crate::framework::usb(&w.build),
        bluetooth: crate::bluetooth::name(w),
        ..Proj::default()
    })
}

/// Builds a project that has no service of its own: only the standard device service.
pub fn bare(contract: &str, w: &Wiring) -> Result<Proj, String> {
    Ok(Proj {
        ns: w.name.clone(),
        device: true,
        ..common(contract, w)?
    })
}

/// Builds the project from the graph of its file, the contract text and the wiring.
pub fn project(f: &irv1::File, contract: &str, w: &Wiring) -> Result<Proj, String> {
    let [svc] = f.services.as_slice() else {
        return Err(format!(
            "{}: the proto must declare exactly one service, it has {}.",
            f.node.name,
            f.services.len()
        ));
    };
    let service = short(&svc.node.name);
    let (mut used, mut singletons, mut named) = (Vec::new(), BTreeMap::new(), BTreeSet::new());
    let methods: Vec<Method> = svc
        .methods
        .iter()
        .map(|m| Method {
            name: short(&m.node.name),
            input: short(&m.input),
            output: short(&m.output),
        })
        .collect();
    for m in &f.messages {
        let n = short(&m.node.name);
        if let Some(p) = m
            .resource
            .as_ref()
            .and_then(|r| r.patterns.first())
            .filter(|p| !p.contains('{'))
        {
            singletons.insert(n.clone(), p.clone());
        }
        if m.fields.iter().any(|x| short(&x.node.name) == "name") {
            named.insert(n);
        }
    }
    for m in f.messages.iter().map(|m| short(&m.node.name)) {
        if methods.iter().any(|x| x.input == m || x.output == m) {
            used.push(m);
        }
    }
    Ok(Proj {
        source: f.node.name.clone(),
        ns: f.package.replace('.', "::"),
        cprefix: f.package.replace('.', "_"),
        service_header: format!("{}/{service}.service.hpp", f.package.replace('.', "/")),
        service,
        methods,
        messages: f.messages.iter().map(|m| short(&m.node.name)).collect(),
        used,
        singletons,
        named,
        retired: contract.replace(' ', "").contains("\"removed\":true"),
        device: w.device_service,
        language: w.language,
        ..common(contract, w)?
    })
}
