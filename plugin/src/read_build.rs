//! Reads the build: block of firmware.yaml.

use crate::error::Error;
use crate::keys;
use crate::model::{At, Build};
use crate::names::{self, Kind};
use crate::read_cx::{Cx, find};
use crate::yaml::{self, Node, Value};

/// Reads a word that becomes a folder name or a text in the generated files, by the one rule of names.rs.
fn word_name(cx: &Cx, n: &Node, path: &str) -> Result<String, Error> {
    let w = cx.word(n, path, &[])?;
    match names::check(Kind::Word, &cx.loc(n.pos), path, w) {
        Some(e) => Err(e),
        None => Ok(w.to_owned()),
    }
}

/// Reads build.transports, a list; empty in a project with config/, where the key is refused.
fn transports(
    cx: &Cx,
    at: yaml::Pos,
    map: &[yaml::Entry],
    config: bool,
) -> Result<Vec<At<String>>, Error> {
    if config {
        return find(map, "transports").map_or(Ok(Vec::new()), |n| {
            Err(cx.bad(n, "build.transports", crate::config_check::NOT_HERE))
        });
    }
    let hint = "Write a list, such as [serial].";
    let tr = cx.required(map, at, "build.", "transports", hint)?;
    let Value::List(items) = &tr.value else {
        return Err(cx.bad(tr, "build.transports", "a list such as [serial]"));
    };
    let ok = ["serial", "usb", "bluetooth", "memory", "udp"];
    let one = |i| {
        cx.word(i, "build.transports", &ok)
            .map(|w| cx.at(w.to_owned(), i))
    };
    items.iter().map(one).collect()
}

/// Reads the build: block.
pub(crate) fn build(cx: &Cx, at: yaml::Pos, n: &Node, config: bool) -> Result<Build, Error> {
    let map = cx.map(n, "build")?;
    keys::check(cx.file, "build", map, keys::BUILD)?;
    let hint = "Write the name of Link's board folder, such as esp32s3.";
    let board = cx.required(map, at, "build.", "board", hint)?;
    let fw = cx.required(
        map,
        at,
        "build.",
        "framework",
        "Write the framework, such as esp-idf.",
    )?;
    Ok(Build {
        board: cx.at(word_name(cx, board, "build.board")?, board),
        framework: cx.at(word_name(cx, fw, "build.framework")?, fw),
        transports: transports(cx, at, map, config)?,
    })
}
