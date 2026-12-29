//! What the device remembers when its power is cut: the message `Remembered` of the
//! project's proto, found by its name as the message `Settings` is. Each field is
//! one value of its own: a key in the store and a `tpp::fw::Remembered<T>` in the
//! application base, which is read before the application starts.

use crate::names::{Kind, problem};
use crate::remembered_shape::{Types, shape};
use kiln_abi::irv1;

/// The most values. The smallest store of the design holds 8, and 4 of them are the library's (`TPP_HW_STORE_LIBRARY_VALUES`).
const MAX_VALUES: usize = 4;
/// The largest field number: the keys are 1001 to 1999 (`tpp::fw::kFirstRememberedKey`).
const MAX_NUMBER: i32 = 999;
/// The most bytes of one value in memory: `Store::kMaxValue` less the 4 bytes of the shape.
const MAX_BYTES: i64 = 230;

/// The type of a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    /// A number or a flag: its name in C, such as int32_t.
    Scalar(&'static str),
    /// An enum or a message: its name in C, as nanopb writes it.
    Named(String),
    /// A string: the bytes with the 0 at its end.
    Text(i64),
}

/// One value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value {
    /// The name of the field.
    pub name: String,
    /// Its number, which gives the key.
    pub number: i32,
    /// Its type.
    pub ty: Type,
    /// The number of the shape: another one when the type or a rule changed.
    pub shape: u32,
}

/// The C type of a scalar of protobuf, as nanopb has it.
fn scalar(ty: &str) -> Option<&'static str> {
    Some(match ty {
        "bool" => "bool",
        "int32" | "sint32" | "sfixed32" => "int32_t",
        "uint32" | "fixed32" => "uint32_t",
        "int64" | "sint64" | "sfixed64" => "int64_t",
        "uint64" | "fixed64" => "uint64_t",
        "float" => "float",
        "double" => "double",
        _ => return None,
    })
}

/// The type of one field, or why it cannot be remembered.
fn type_of(x: &irv1::Field, types: &Types) -> Result<Type, String> {
    if !matches!(x.cardinality.as_str(), "singular" | "optional") || types.in_choice(x) {
        return Err("a field of Remembered is one value: not repeated, no map and not in a oneof. Put a list into a message that a method carries, and use that message here".into());
    }
    if let Some(ty) = scalar(&x.type_) {
        return Ok(Type::Scalar(ty));
    }
    match x.type_.as_str() {
        "string" => match crate::remembered_shape::max_bytes(x) {
            Some(max) if (1..MAX_BYTES).contains(&max) => Ok(Type::Text(max + 1)),
            _ => Err(format!(
                "a string must have (buf.validate.field).string.max_bytes, from 1 to {}",
                MAX_BYTES - 1
            )),
        },
        "enum" => types
            .enum_(&x.type_name)
            .map(|_| types.c_name(&x.type_name)),
        "message" => types
            .bounded(&x.type_name)
            .map(|()| types.c_name(&x.type_name)),
        t => Err(format!(
            "its type is {t}; a value is a number, a bool, an enum, a string or a message"
        )),
    }
}

/// Returns the values of the message Remembered in the order of their numbers; none when the proto has no such message.
pub fn values(file: &irv1::File) -> Result<Vec<Value>, String> {
    let named = |m: &&irv1::Message| m.node.name.rsplit('.').next() == Some("Remembered");
    let Some(message) = file.messages.iter().find(named) else {
        return Ok(Vec::new());
    };
    let types = Types::new(file);
    let mut out = Vec::new();
    for x in &message.fields {
        let name = x.node.name.rsplit('.').next().unwrap_or_default();
        let refuse = |why: String| {
            format!(
                "{}: Remembered.{name}: {why}. The message Remembered lists what the device keeps over a power cut; a message for something else needs another name.",
                file.node.name
            )
        };
        if let Some(why) = problem(Kind::Remembered, name) {
            return Err(refuse(format!("the name cannot be used: {why}")));
        }
        if x.number > MAX_NUMBER {
            return Err(refuse(format!("its number is above {MAX_NUMBER}")));
        }
        out.push(Value {
            name: name.into(),
            number: x.number,
            ty: type_of(x, &types).map_err(refuse)?,
            shape: shape(x, &types),
        });
    }
    if out.len() > MAX_VALUES {
        return Err(format!(
            "{}: Remembered has {} fields; a device remembers at most {MAX_VALUES} values. Put what belongs together into one message.",
            file.node.name,
            out.len()
        ));
    }
    out.sort_by_key(|v| v.number);
    Ok(out)
}
