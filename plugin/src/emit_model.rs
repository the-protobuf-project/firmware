//! What the four application files need to know, read from kiln's graph of
//! the project's proto file, from Link's contract and from the wiring. Nothing
//! of one project is written here.

use crate::model::{Language, Pin, Role, Wiring};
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
    /// The language of the owner's code.
    pub language: Language,
    /// True when the device answers the standard service (device_service: true).
    pub device: bool,
    /// True when Link runs over the chip's own USB socket (transports: [usb]).
    pub usb: bool,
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

/// The parts that the app base holds, one for each row of kWiring.
fn parts(w: &Wiring) -> Vec<PartDecl> {
    let rows = w
        .parts
        .iter()
        .filter(|p| matches!(p.pin.as_ref().map(|p| &p.value), Some(Pin::Number(_))));
    rows.enumerate()
        .filter_map(|(row, p)| {
            let ws = p.kind.as_ref().is_some_and(|k| k.value == "ws2812");
            let (ty, args) = match p.role {
                Role::Output if ws => ("tpp::fw::RgbLed", String::new()),
                Role::Output if p.part_type == "dimmer" => {
                    ("tpp::fw::Dimmer", crate::emit_parts::dimmer_args(p))
                }
                Role::Output => ("tpp::fw::Led", String::new()),
                Role::Input => ("tpp::fw::Button", crate::emit_parts::button_args(p)),
                Role::Sensor if p.part_type == "analog" => ("tpp::fw::AnalogSensor", String::new()),
                Role::Sensor => return None,
            };
            Some(PartDecl {
                ty,
                name: ident(&p.name),
                at: p.at.to_string(),
                row,
                args,
                button: p.role == Role::Input,
            })
        })
        .collect()
}

/// Builds a project that has no service of its own: only the standard device service.
pub fn bare(contract: &str, w: &Wiring) -> Result<Proj, String> {
    Ok(Proj {
        name: w.name.clone(),
        ns: w.name.clone(),
        max_message: number(contract, "max_message").ok_or("the contract has no max_message")?,
        parts: parts(w),
        device: true,
        usb: crate::framework::usb(&w.build),
        ..Proj::default()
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
    let max_message = number(contract, "max_message").ok_or("the contract has no max_message")?;
    Ok(Proj {
        name: w.name.clone(),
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
        max_message,
        retired: contract.replace(' ', "").contains("\"removed\":true"),
        parts: parts(w),
        device: w.device_service,
        usb: crate::framework::usb(&w.build),
        language: w.language,
        settings: None,
    })
}
