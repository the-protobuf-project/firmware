//! The range of one setting, from the rules of its field.

use crate::settings_rules::{Item, items, rules, varint};
use kiln_abi::irv1;

/// The largest number an `unsigned_value` carries.
pub const MAX_UNSIGNED: i64 = 4_294_967_295;
/// The most bytes a `bytes_value` carries.
pub const MAX_BYTES: i64 = 16;

/// The name of a rule, for a message: names has those of its type in the order of their numbers from 1.
fn refused(names: &str, item: &Item, what: &str) -> String {
    let (Item::Number(n, _) | Item::Bytes(n, _)) = item;
    let at = usize::try_from(*n).unwrap_or(0);
    let name = names.split(' ').nth(at.wrapping_sub(1));
    let name = name.map_or_else(|| format!("number {n}"), Into::into);
    format!("the device cannot check the rule {name}: {what}")
}

/// The rules of numbers, by number.
const NUMBER_RULES: &str = "const lt lte gt gte in not_in example";
/// The rules of bytes.
const BYTES_RULES: &str =
    "const min_len max_len pattern prefix suffix contains in not_in ip ipv4 ipv6 len example";
/// The rules of an enum.
const ENUM_RULES: &str = "const defined_only in not_in example";

/// Refuses every rule of a bool: yes and no are always both allowed.
pub fn flag(field: &irv1::Field) -> Result<(i64, i64), String> {
    let what = "a bool setting may have no rule";
    match items(&rules(field, 13)?).ok_or(what)?.first() {
        Some(item) => Err(refused("const example", item, what)),
        None => Ok((0, 1)),
    }
}

/// Returns the smallest and the largest value of a number field inside low..=high.
pub fn number(field: &irv1::Field, member: u32, low: i64, high: i64) -> Result<(i64, i64), String> {
    let what = "its range may use only gte, gt, lte and lt";
    let bytes = rules(field, member)?;
    let (mut min, mut max) = (low, high);
    for item in items(&bytes).ok_or(what)? {
        match item {
            Item::Number(2, n) => max = max.min(n.saturating_sub(1)),
            Item::Number(3, n) => max = max.min(n),
            Item::Number(4, n) => min = min.max(n.saturating_add(1)),
            Item::Number(5, n) => min = min.max(n),
            other => return Err(refused(NUMBER_RULES, &other, what)),
        }
    }
    check(min, max)
}

/// Returns the shortest and the longest length of a bytes field; the longest must be written.
pub fn length(field: &irv1::Field) -> Result<(i64, i64), String> {
    let what = "its rules may use only min_len, max_len and len";
    let bytes = rules(field, 15)?;
    let (mut min, mut max) = (0, None);
    for item in items(&bytes).ok_or(what)? {
        match item {
            Item::Number(2, n) => min = n,
            Item::Number(3, n) => max = Some(n),
            Item::Number(13, n) => (min, max) = (n, Some(n)),
            other => return Err(refused(BYTES_RULES, &other, what)),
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
    let bytes = rules(field, 16)?;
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
            other => return Err(refused(ENUM_RULES, &other, what)),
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
