//! The generator. It reads firmware.yaml, checks the wiring and writes the
//! wiring table, gen/firmware/NAME.wiring.hpp. It needs no proto: the
//! parameters wiring=, contract=, runtime= and release= say what to read.
//!
//! The row type that the table uses is defined by the device library, in
//! <tpp/firmware/wiring.hpp>. Until it exists, this is the shape the emitter
//! expects (change `wiring_hpp` below if the library's differs):
//!
//! ```text
//! namespace tpp::fw {
//! enum class PinRole { Output, Input, Sensor };
//! enum class Level { Low, High, None };   // None: no safe level (not an output)
//! struct WiredPin {
//!   const char* part; std::uint8_t pin; PinRole role;
//!   Level active; Level safe; bool needs_link;
//! };
//! }
//! ```

use crate::check::{self, Rules, safe_level};
use crate::error::Error;
use crate::error_text::join;
use crate::keys::nearest;
use crate::model::{Level, Part, Pin, Role, Wiring};
use crate::read;
use kiln_abi::header::{self, Info};
use kiln_abi::plugin::{Gen, GenResult};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::PathBuf;

/// The plugin parameters, as the owner gives them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Params {
    /// wiring=PATH: firmware.yaml.
    pub wiring: String,
    /// contract=PATH: Link's contract JSON; read by the half that writes the application base.
    pub contract: Option<String>,
    /// runtime=PATH: the runtime-cpp checkout.
    pub runtime: Option<String>,
    /// release=true: a release build.
    pub release: bool,
}

/// The names of the parameters.
const PARAMS: &[&str] = &["wiring", "contract", "runtime", "release"];

/// Builds the error of a parameter.
fn param_err(name: &str, why: String) -> Error {
    Error::Param {
        name: name.into(),
        why,
    }
}

/// Reads the parameters from the map of "--firmware_opt" or "-C firmware.NAME=".
pub fn params(map: &BTreeMap<String, String>) -> Result<Params, Error> {
    if let Some(k) = map.keys().find(|k| !PARAMS.contains(&k.as_str())) {
        let near = nearest(k, PARAMS).map_or(String::new(), |n| format!(" Did you mean `{n}`?"));
        return Err(param_err(
            k,
            format!(
                "unknown parameter.{near} The parameters are: {}.",
                PARAMS.join(", ")
            ),
        ));
    }
    let Some(wiring) = map.get("wiring") else {
        return Err(param_err("wiring", "is not set. Give the path of firmware.yaml: --firmware_opt=wiring=firmware.yaml, or -C firmware.wiring=firmware.yaml.".into()));
    };
    let release = match map.get("release").map(String::as_str) {
        None | Some("false") => false,
        Some("true") => true,
        Some(v) => {
            return Err(param_err(
                "release",
                format!("must be true or false, not `{v}`."),
            ));
        }
    };
    let get = |k: &str| map.get(k).cloned();
    Ok(Params {
        wiring: wiring.clone(),
        contract: get("contract"),
        runtime: get("runtime"),
        release,
    })
}

/// Reads a file that a parameter names, or says which parameter and path failed.
fn read_file(name: &str, path: &str) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|e| {
        param_err(name, format!("cannot read `{path}`: {e}. Give a path that exists, relative to where the tool runs."))
    })
}

/// Finds the wiring, checks it and returns it, or every error found, one per line.
pub fn load(p: &Params) -> Result<Wiring, String> {
    let text = read_file("wiring", &p.wiring).map_err(|e| e.to_string())?;
    if let Some(c) = &p.contract {
        read_file("contract", c).map_err(|e| e.to_string())?;
    }
    if let Some(r) = p.runtime.as_ref().filter(|r| !PathBuf::from(r).is_dir()) {
        return Err(param_err(
            "runtime",
            format!("`{r}` is not a folder. Give the runtime-cpp checkout."),
        )
        .to_string());
    }
    let w = read::read(&p.wiring, &text).map_err(|e| e.to_string())?;
    let rules = Rules {
        release: p.release,
        runtime: p.runtime.as_ref().map(PathBuf::from),
    };
    match check::check(&w, &rules) {
        errors if errors.is_empty() => Ok(w),
        errors => Err(join(&errors)),
    }
}

/// Writes one row of the table.
fn row(out: &mut String, p: &Part) -> std::fmt::Result {
    let Some(Pin::Number(pin)) = p.pin.as_ref().map(|p| &p.value) else {
        return Ok(());
    };
    let role = match p.role {
        Role::Output => "Output",
        Role::Input => "Input",
        Role::Sensor => "Sensor",
    };
    let lv = |l: Level| if l == Level::High { "High" } else { "Low" };
    let safe = safe_level(p).map_or("None", lv);
    writeln!(
        out,
        "    {{.part = \"{}\", .pin = {pin}, .role = tpp::fw::PinRole::{role}, .active = tpp::fw::Level::{}, .safe = tpp::fw::Level::{safe}, .needs_link = {}}},",
        p.name,
        lv(p.active),
        p.needs_link.value
    )
}

/// Returns the text of NAME.wiring.hpp. head is the comment at the top.
pub fn wiring_hpp(w: &Wiring, head: &str) -> Result<String, std::fmt::Error> {
    let guard = format!("{}_WIRING_HPP_", w.name.to_uppercase());
    let mut out = format!(
        "{head}\n\n#ifndef {guard}\n#define {guard}\n\n#include <cstddef>\n#include <tpp/firmware/wiring.hpp>\n\nnamespace {} {{\n\n",
        w.name
    );
    out.push_str("/// The wired pins of the project, from firmware.yaml.\n");
    if w.parts.is_empty() {
        out.push_str("inline constexpr const tpp::fw::WiredPin* kWiring = nullptr;\n");
    } else {
        out.push_str("inline constexpr tpp::fw::WiredPin kWiring[] = {\n");
        w.parts.iter().try_for_each(|p| row(&mut out, p))?;
        out.push_str("};\n");
    }
    write!(
        out,
        "/// How many pins are wired.\ninline constexpr std::size_t kWiringCount = {};\n\n}}  // namespace {}\n\n#endif  // {guard}\n",
        w.parts.len(),
        w.name
    )?;
    Ok(out)
}

/// Returns the name and the text of the file to write, or the errors.
pub fn render(map: &BTreeMap<String, String>) -> Result<(String, String), String> {
    let w = load(&params(map).map_err(|e| e.to_string())?)?;
    let info = Info {
        plugin_version: crate::VERSION.into(),
        // No compiler line: kiln, protoc and buf must write the same bytes.
        source: w.proto.clone(),
        ..Info::default()
    };
    let text = wiring_hpp(&w, &header::render("//", &info)).map_err(|e| e.to_string())?;
    Ok((format!("gen/firmware/{}.wiring.hpp", w.name), text))
}

/// Writes the wiring table of the project.
pub fn generate(g: &Gen) -> GenResult {
    let (name, text) = render(&g.params())?;
    g.write(name, text);
    Ok(())
}
