//! The option `(buf.validate.field)` of one setting, as kiln gives it (the message
//! FieldRules in the protobuf wire format): its rules, and the refusal of each one
//! that the device would not check.

use kiln_abi::irv1;

/// One field of an encoded message: its number, and its number value or its bytes.
pub(crate) enum Item<'a> {
    /// A varint.
    Number(u32, i64),
    /// A length-delimited value.
    Bytes(u32, &'a [u8]),
}

/// Reads a varint at the start of data and moves data behind it.
pub(crate) fn varint(data: &mut &[u8]) -> Option<u64> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let (byte, rest) = data.split_first()?;
        *data = rest;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

/// Reads the fields of an encoded message; None when it has another shape than these rules have.
pub(crate) fn items(mut data: &[u8]) -> Option<Vec<Item<'_>>> {
    let mut out = Vec::new();
    while !data.is_empty() {
        let key = varint(&mut data)?;
        let number = u32::try_from(key >> 3).ok()?;
        let value = varint(&mut data)?;
        match key & 7 {
            0 => out.push(Item::Number(number, value.cast_signed())),
            2 => {
                let (bytes, rest) = data.split_at_checked(usize::try_from(value).ok()?)?;
                data = rest;
                out.push(Item::Bytes(number, bytes));
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The name of a member of FieldRules, for a message.
fn member_name(number: u32) -> String {
    const NAMES: &[(u32, &str)] = &[
        (1, "float"),
        (2, "double"),
        (3, "int32"),
        (4, "int64"),
        (5, "uint32"),
        (6, "uint64"),
        (7, "sint32"),
        (8, "sint64"),
        (9, "fixed32"),
        (10, "fixed64"),
        (11, "sfixed32"),
        (12, "sfixed64"),
        (13, "bool"),
        (14, "string"),
        (15, "bytes"),
        (16, "enum"),
        (18, "repeated"),
        (19, "map"),
        (23, "cel"),
        (25, "required"),
        (27, "ignore"),
        (29, "cel_expression"),
    ];
    let found = NAMES.iter().find(|(n, _)| *n == number);
    found.map_or_else(|| format!("number {number}"), |(_, name)| (*name).into())
}

/// The rules of one type inside FieldRules (int32 is 3, int64 4, bool 13, bytes 15, enum 16); empty when there are none.
/// A rule of another kind is an error: the device would not check it, and nobody would know.
pub(crate) fn rules(field: &irv1::Field, member: u32) -> Result<Vec<u8>, String> {
    let mut found = Vec::new();
    for o in &field.node.options {
        if o.name != "buf.validate.field" {
            continue;
        }
        for item in items(&o.value).ok_or("its rules cannot be read")? {
            match item {
                Item::Bytes(n, bytes) if n == member => found.extend_from_slice(bytes), // protobuf merges a message that comes in pieces
                Item::Number(25 | 27, 0) => {} // required: false, ignore: IGNORE_UNSPECIFIED
                Item::Number(n, _) | Item::Bytes(n, _) => {
                    return Err(format!(
                        "the device cannot check (buf.validate.field).{}; it checks only the rules of the type {} (settings_allowed of the application can check more)",
                        member_name(n),
                        member_name(member)
                    ));
                }
            }
        }
    }
    Ok(found)
}
