//! The settings of a product: the message `Settings` of its proto with the defaults
//! of the block `settings:` of firmware.yaml, as the rows that the device library
//! reads (`tpp::fw::SettingRow`). The standard service then answers the setting
//! commands by field number (proto/README.md, "Settings").

use crate::model::Wiring;
use crate::settings_range::{MAX_UNSIGNED, choice, flag, length, number};
use kiln_abi::irv1;

/// The most settings of a product: `tpp::fw::Settings::kMaxRows`.
const MAX_ROWS: usize = 63;
/// The most bytes of all settings together: `tpp::fw::Store::kMaxValue`.
const MAX_RECORD: usize = 234;

/// The type of a setting, as `tpp::fw::SettingKind` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// bool.
    Flag,
    /// int64, from 0.
    Unsigned,
    /// int32 or an enum.
    Signed,
    /// bytes.
    Bytes,
}

/// One setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The name of the field.
    pub name: String,
    /// Its number.
    pub number: i32,
    /// Its type.
    pub kind: Kind,
    /// True for a field with INPUT_ONLY: it may be written and is never told.
    pub secret: bool,
    /// The smallest value, or the shortest length.
    pub min: i64,
    /// The largest value, or the longest length.
    pub max: i64,
    /// The default; 0 for bytes, which are empty until they are written.
    pub default: i64,
}

/// The last segment of a dotted name.
fn short(n: &str) -> &str {
    n.rsplit('.').next().unwrap_or(n)
}

/// The type and the range of a field, or why it cannot be a setting.
fn shape(x: &irv1::Field, enums: &[&irv1::Enum]) -> Result<(Kind, i64, i64), String> {
    // protobuf makes a oneof `_NAME` for an `optional` field NAME: that one is no choice
    let alone = x.oneof.is_empty() || x.oneof == format!("_{}", short(&x.node.name));
    if !alone || !matches!(x.cardinality.as_str(), "singular" | "optional") {
        return Err("a setting is one value: not repeated, no map and not in a oneof".into());
    }
    let with = |k, (min, max)| (k, min, max);
    match x.type_.as_str() {
        "bool" => flag(x).map(|r| with(Kind::Flag, r)),
        "int32" => number(x, 3, i32::MIN.into(), i32::MAX.into()).map(|r| with(Kind::Signed, r)),
        "int64" => number(x, 4, 0, MAX_UNSIGNED).map(|r| with(Kind::Unsigned, r)),
        "enum" => {
            let e = enums.iter().find(|e| e.node.name == x.type_name);
            let e = e.ok_or("its enum must be in the same file")?;
            choice(x, e).map(|r| with(Kind::Signed, r))
        }
        "bytes" => length(x).map(|r| with(Kind::Bytes, r)),
        t => Err(format!(
            "its type is {t}; a setting is a bool, int32, int64, enum or bytes"
        )),
    }
}

/// The bytes that protobuf needs for a number.
fn varint_size(v: i64) -> usize {
    let bits = 64 - v.cast_unsigned().leading_zeros().min(63);
    usize::try_from(bits.div_ceil(7)).unwrap_or(10)
}

/// The most bytes of one row in the record.
fn size(r: &Row) -> usize {
    let key = varint_size(i64::from(r.number) << 3);
    let value = match r.kind {
        Kind::Bytes => 1 + usize::try_from(r.max).unwrap_or(0),
        _ => varint_size(r.min).max(varint_size(r.max)),
    };
    key + value
}

/// The default of a field from firmware.yaml, checked.
fn default(w: &Wiring, name: &str, kind: Kind, min: i64, max: i64) -> Result<i64, String> {
    let entry = w.settings.iter().find(|s| s.name == name);
    let at = |line: usize| format!("{}:{line}: settings.{name}", w.file);
    match (entry, kind) {
        (None, Kind::Bytes) => Ok(0),
        (Some(s), Kind::Bytes) => Err(format!(
            "{} has type bytes, which has no default here: it is empty until it is written. Remove the line.",
            at(s.default.at.line)
        )),
        (None, _) => Err(format!(
            "{}: settings.{name} is missing: write its default, {min} to {max}, in the block settings:.",
            w.file
        )),
        (Some(s), _) if s.flag != (kind == Kind::Flag) => Err(format!(
            "{} must be {}.",
            at(s.default.at.line),
            if kind == Kind::Flag {
                "true or false"
            } else {
                "a whole number"
            }
        )),
        (Some(s), _) if !(min..=max).contains(&s.default.value) => Err(format!(
            "{} is {}, outside the range of the proto, {min} to {max}.",
            at(s.default.at.line),
            s.default.value
        )),
        (Some(s), _) => Ok(s.default.value),
    }
}

/// Returns the settings of the project in the order of their numbers; none without the standard service.
pub fn rows(w: &Wiring, file: &irv1::File) -> Result<Vec<Row>, String> {
    if !w.device_service {
        return Ok(Vec::new());
    }
    let message = crate::settings_service::message(file);
    let fields = message.map_or(&[][..], |m| &m.fields);
    if let Some(s) = w
        .settings
        .iter()
        .find(|s| !fields.iter().any(|f| short(&f.node.name) == s.name))
    {
        return Err(format!(
            "{}:{}: settings.{} is no field of a message Settings in {}.",
            w.file,
            s.default.at.line,
            s.name,
            if w.proto.is_empty() {
                "a proto of the project"
            } else {
                &w.proto
            }
        ));
    }
    if let Some(o) = message.and_then(|m| {
        m.node
            .options
            .iter()
            .find(|o| o.name.starts_with("buf.validate."))
    }) {
        return Err(format!(
            "{}: Settings: the device cannot check ({}); write settings_allowed in the application for a rule over several settings.",
            w.proto, o.name
        ));
    }
    let inner = message.iter().flat_map(|m| &m.enums);
    let enums: Vec<_> = file.enums.iter().chain(inner).collect();
    let mut rows = Vec::new();
    for x in fields {
        let name = short(&x.node.name);
        let refuse = |why: String| format!("{}: Settings.{name}: {why}.", w.proto);
        if let Some(why) = crate::names::problem(crate::names::Kind::Setting, name) {
            return Err(refuse(format!("the name cannot be used: {why}")));
        }
        let (kind, min, max) = shape(x, &enums).map_err(refuse)?;
        rows.push(Row {
            name: name.into(),
            number: x.number,
            kind,
            secret: x.behavior.iter().any(|b| b == "input_only"),
            min,
            max,
            default: default(w, name, kind, min, max)?,
        });
    }
    rows.sort_by_key(|r| r.number);
    let bytes: usize = rows.iter().map(size).sum();
    if rows.len() > MAX_ROWS || bytes > MAX_RECORD {
        return Err(format!(
            "{}: Settings has {} fields of up to {bytes} bytes; the store keeps at most {MAX_ROWS} settings and {MAX_RECORD} bytes.",
            w.proto,
            rows.len()
        ));
    }
    Ok(rows)
}
