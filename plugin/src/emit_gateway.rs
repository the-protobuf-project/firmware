//! The two files of the gateway that depend on the proto: src/table.rs, the facts of the link and a row for each method, and src/handlers.rs, each row given to
//! the server. They are made when firmware.yaml says `gateway: true`. The rest of the gateway is the same for every project (a template of `fw`) or comes from
//! protoc-gen-service, and what it runs on is the library tpp-link-host of runtime-cpp.

use crate::emit_ctl::command;
use crate::error::Error;
use crate::model::Wiring;
use kiln_abi::irv1;
use std::fmt::Write;

/// Refuses a gateway for a device that it could not reach, or that has nothing to serve.
pub fn check(w: &Wiring) -> Result<(), Error> {
    let bad = |want: &str| {
        Err(Error::BadValue {
            at: w.gateway.at.clone(),
            path: "gateway".into(),
            want: want.into(),
            got: "true".into(),
        })
    };
    let cable = |t: &str| matches!(t, "serial" | "usb");
    let transports = &w.build.transports;
    if !w.gateway.value {
        Ok(())
    } else if w.proto.is_empty() {
        bad("false in a project without a proto: the gateway serves the service of the project")
    } else if !transports.is_empty() && !transports.iter().any(|t| cable(&t.value)) {
        bad(
            "false in a project without serial or usb in build.transports: the gateway reaches the device over a cable",
        )
    } else {
        Ok(())
    }
}

/// The last segment of a dotted name.
fn short(n: &str) -> &str {
    n.rsplit('.').next().unwrap_or(n)
}

/// SwitchLed is switch_led: the name of a method or a service in Rust.
pub fn snake(name: &str) -> String {
    command(name).replace('-', "_")
}

/// The text behind `"key":` in a piece of the contract.
fn value<'a>(text: &'a str, key: &str) -> Result<&'a str, String> {
    let found = text.split_once(&format!("\"{key}\":"));
    Ok(found
        .ok_or_else(|| format!("the contract has no {key}"))?
        .1
        .trim_start())
}

/// The number behind `"key":`.
fn number(text: &str, key: &str) -> Result<u32, String> {
    let digits = value(text, key)?
        .split(|c: char| !c.is_ascii_digit())
        .next();
    let read = digits.and_then(|d| d.parse().ok());
    read.ok_or_else(|| format!("{key} of the contract is no number"))
}

/// The digests of the name table, d(0) to d(n). The contract has their bytes in the order of the line, so the first pair of digits is the lowest.
fn digests(contract: &str) -> Result<Vec<u32>, String> {
    let list = value(contract, "digests")?;
    let list = list.split(']').next().unwrap_or_default();
    let words = list.split('"').skip(1).step_by(2);
    words
        .map(|w| {
            u32::from_str_radix(w, 16)
                .map(u32::swap_bytes)
                .map_err(|_| format!("the digest `{w}` of the contract is no number"))
        })
        .collect()
}

/// The part of the contract that is about one method; every method starts with its channel.
fn item<'a>(contract: &'a str, name: &str) -> Result<&'a str, String> {
    let own = format!("\"full_name\": \"{name}\"");
    let mut items = contract.split("\"channel\":").skip(1);
    let found = items.find(|i| i.contains(&own));
    let at = found.ok_or_else(|| format!("the contract has no method {name}"))?;
    let start = at.as_ptr() as usize - contract.as_ptr() as usize - "\"channel\":".len();
    Ok(&contract[start..start + "\"channel\":".len() + at.len()])
}

/// What of a method is a stream: the name in tpp-link-host, and the function of the bridge.
fn kind(m: &irv1::Method) -> (&'static str, &'static str) {
    match (m.client_streaming, m.server_streaming) {
        (false, false) => ("Unary", "unary"),
        (false, true) => ("ReplyStream", "reply_stream"),
        (true, false) => ("RequestStream", "request_stream"),
        (true, true) => ("BothStreams", "both_streams"),
    }
}

/// Returns src/table.rs.
pub fn table(service: &irv1::Service, contract: &str, head: &str) -> Result<String, String> {
    let mut out = format!(
        "{head}\n\n//! What the link needs to know of the proto: the digests that both sides compare, and a row for each method.\n\nuse tpp_link_host::{{Kind, Method, Table}};\n\n"
    );
    let words: Vec<String> = digests(contract)?
        .iter()
        .map(|d| format!("{d:#010x}"))
        .collect();
    let schema = value(contract, "schema_digest")?;
    let _ = write!(
        out,
        "/// The facts of the link.\npub static TABLE: Table = Table {{\n    digests: &[{}],\n    schema: {:#010x},\n    channels: {},\n    max_message: {},\n}};\n",
        words.join(", "),
        number(schema, "u32")?,
        number(contract, "channels_needed")?,
        number(contract, "max_message")?
    );
    for m in &service.methods {
        let name = &m.node.name;
        let row = item(contract, name)?;
        if !row.contains("\"direction\": \"host_to_device\"") || row.contains("\"kind\": \"topic\"")
        {
            return Err(format!(
                "firmware.yaml: gateway: true cannot be: {name} is a topic or a call of the device, and the gateway carries only calls to the device. Say gateway: false."
            ));
        }
        let _ = write!(
            out,
            "\n/// {}\npub static {}: Method = Method {{\n    name: \"{name}\",\n    kind: Kind::{},\n    id: {},\n    channel: {},\n    deadline_ms: {},\n    max_request: {},\n}};\n",
            short(name),
            snake(short(name)).to_uppercase(),
            kind(m).0,
            number(row, "id")?,
            number(row, "channel")?,
            number(row, "deadline_ms")?,
            number(value(row, "input")?, "max_size")?
        );
    }
    Ok(out)
}

/// Returns src/handlers.rs.
pub fn handlers(service: &irv1::Service, head: &str) -> String {
    let field = snake(short(&service.node.name));
    let mut out = format!(
        "{head}\n\n//! The handler of each method: the bridge carries its bytes to the device and back.\n\nuse crate::bridge::Bridge;\nuse crate::service::app::Handlers;\nuse crate::table;\n\n/// Every handler of the server.\npub fn handlers(bridge: &Bridge) -> Handlers {{\n    let mut all = Handlers::default();\n    all.{field} = all\n        .{field}"
    );
    for m in &service.methods {
        let name = snake(short(&m.node.name));
        let _ = write!(
            out,
            "\n        .{name}(bridge.{}(&table::{}, \"{}\"))",
            kind(m).1,
            name.to_uppercase(),
            m.input
        );
    }
    out + ";\n    all\n}\n"
}
