//! The range of one setting: the option `(buf.validate.field)` of its field, as kiln
//! gives it (the message FieldRules in the protobuf wire format).

use kiln_abi::irv1;

/// The largest number an `unsigned_value` carries.
pub const MAX_UNSIGNED: i64 = 4_294_967_295;
/// The most bytes a `bytes_value` carries.
pub const MAX_BYTES: i64 = 16;

/// One field of an encoded message: its number, and its number value or its bytes.
enum Item<'a> {
    /// A varint.
    Number(u32, i64),
    /// A length-delimited value.
    Bytes(u32, &'a [u8]),
}

/// Reads a varint at the start of data and moves data behind it.
fn varint(data: &mut &[u8]) -> Option<u64> {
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
fn items(mut data: &[u8]) -> Option<Vec<Item<'_>>> {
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

/// The rules of one type inside FieldRules (int32 is 3, int64 4, bytes 15, enum 16); empty when there are none.
fn rules(field: &irv1::Field, member: u32) -> Option<Vec<u8>> {
    let mut found = Vec::new();
    for o in &field.node.options {
        if o.name != "buf.validate.field" {
            continue;
        }
        for item in items(&o.value)? {
            if let Item::Bytes(n, bytes) = item
                && n == member
            {
                found.extend_from_slice(bytes); // protobuf merges a message that comes in pieces
            }
        }
    }
    Some(found)
}

/// Returns the smallest and the largest value of a number field inside low..=high.
pub fn number(field: &irv1::Field, member: u32, low: i64, high: i64) -> Result<(i64, i64), String> {
    let what = "its range may use only gte, gt, lte and lt";
    let bytes = rules(field, member).ok_or(what)?;
    let (mut min, mut max) = (low, high);
    for item in items(&bytes).ok_or(what)? {
        match item {
            Item::Number(2, n) => max = max.min(n.saturating_sub(1)),
            Item::Number(3, n) => max = max.min(n),
            Item::Number(4, n) => min = min.max(n.saturating_add(1)),
            Item::Number(5, n) => min = min.max(n),
            _ => return Err(what.into()),
        }
    }
    check(min, max)
}

/// Returns the shortest and the longest length of a bytes field; the longest must be written.
pub fn length(field: &irv1::Field) -> Result<(i64, i64), String> {
    let what = "its rules may use only min_len, max_len and len";
    let bytes = rules(field, 15).ok_or(what)?;
    let (mut min, mut max) = (0, None);
    for item in items(&bytes).ok_or(what)? {
        match item {
            Item::Number(2, n) => min = n,
            Item::Number(3, n) => max = Some(n),
            Item::Number(13, n) => (min, max) = (n, Some(n)),
            _ => return Err(what.into()),
        }
    }
    match max {
        Some(max) if (0..=MAX_BYTES).contains(&max) => check(min, max),
        _ => Err(format!(
            "it must have (buf.validate.field).bytes.max_len of at most {MAX_BYTES}"
        )),
    }
}

/// Returns the smallest and the largest value of an enum field. The device checks only these two, so
/// the values between them must all exist.
pub fn choice(field: &irv1::Field, e: &irv1::Enum) -> Result<(i64, i64), String> {
    let what = "its rules may use only defined_only and not_in";
    let bytes = rules(field, 16).ok_or(what)?;
    let mut values: Vec<i64> = e.values.iter().map(|v| v.number.into()).collect();
    for item in items(&bytes).ok_or(what)? {
        match item {
            Item::Number(2, _) => {} // defined_only: always so for a setting
            Item::Number(4, n) => values.retain(|v| *v != n),
            Item::Bytes(4, mut packed) => {
                while !packed.is_empty() {
                    let n = varint(&mut packed).ok_or(what)?.cast_signed();
                    values.retain(|v| *v != n);
                }
            }
            _ => return Err(what.into()),
        }
    }
    values.sort_unstable();
    values.dedup();
    let (Some(min), Some(max)) = (values.first(), values.last()) else {
        return Err("no value of its enum is allowed".into());
    };
    if values.windows(2).any(|w| w[1] != w[0] + 1) {
        return Err("the numbers of its enum must follow each other with no gap".into());
    }
    Ok((*min, *max))
}

/// Refuses an empty range.
fn check(min: i64, max: i64) -> Result<(i64, i64), String> {
    if min > max {
        return Err(format!("its range {min} to {max} has no value"));
    }
    Ok((min, max))
}
