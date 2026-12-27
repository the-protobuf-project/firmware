//! Reads the optional find: block of firmware.yaml: how phones find the board.

use crate::error::Error;
use crate::keys;
use crate::model::{At, Find};
use crate::read_cx::{Cx, find};
use crate::yaml::Entry;

/// The most bytes of a name: an AD structure of the scan response is 2 bytes of header and the name.
const MAX_NAME: usize = 29;

/// Reads the find: block, or None when the file has none.
pub(crate) fn read(cx: &Cx, top: &[Entry]) -> Result<Option<Find>, Error> {
    let Some(e) = top.iter().find(|e| e.key == "find") else {
        return Ok(None);
    };
    let map = cx.map(&e.node, "find")?;
    keys::check(cx.file, "find", map, keys::FIND)?;
    let hint = "Write the name phones see, such as \"Blink\".";
    let n = cx.required(map, e.pos, "find.", "name", hint)?;
    let name = cx.scalar(n, "find.name")?.text.clone();
    let ok = name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b' ' || b == b'_' || b == b'-' || b == b'.');
    if !ok || name.len() > MAX_NAME {
        return Err(cx.bad(
            n,
            "find.name",
            "at most 29 letters, digits, spaces, _, - or .",
        ));
    }
    let flag = |key: &str| -> Result<bool, Error> {
        find(map, key).map_or(Ok(true), |n| cx.flag(n, &format!("find.{key}")))
    };
    let (apple, android) = (flag("apple")?, flag("android")?);
    let fast_pair = match find(map, "fast_pair") {
        None => None,
        Some(n) => {
            let path = cx.scalar(n, "find.fast_pair")?.text.clone();
            if !android {
                return Err(cx.bad(
                    n,
                    "find.fast_pair",
                    "left out, because Fast Pair is for Android phones and android is false",
                ));
            }
            Some(At {
                value: path,
                at: cx.loc(n.pos),
            })
        }
    };
    Ok(Some(Find {
        name: cx.at(name, n),
        apple,
        android,
        fast_pair,
    }))
}
