//! Reads firmware.yaml into the model of model.rs: the shape only (keys, kinds
//! of value). The rules about the wiring are in check.rs.

use crate::error::Error;
use crate::keys;
use crate::model::{At, Build, Language, Setting, Switches, Wiring};
use crate::read_cx::{Cx, find, plain_block};
use crate::read_part::part;
use crate::yaml::{self, Node, Value};

/// Reads the build: block.
fn build(cx: &Cx, at: yaml::Pos, n: &Node) -> Result<Build, Error> {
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
    let tr = cx.required(
        map,
        at,
        "build.",
        "transports",
        "Write a list, such as [serial].",
    )?;
    let Value::List(items) = &tr.value else {
        return Err(cx.bad(tr, "build.transports", "a list such as [serial]"));
    };
    let ok = ["serial", "bluetooth", "memory", "udp"];
    let transports = items.iter().map(|i| {
        cx.word(i, "build.transports", &ok)
            .map(|w| cx.at(w.to_owned(), i))
    });
    Ok(Build {
        board: cx.at(cx.word(board, "build.board", &[])?.to_owned(), board),
        framework: cx.at(cx.word(fw, "build.framework", &[])?.to_owned(), fw),
        transports: transports.collect::<Result<_, _>>()?,
    })
}

/// Reads firmware.yaml text. file names it in the messages.
pub fn read(file: &str, text: &str) -> Result<Wiring, Error> {
    let root = yaml::parse(file, text)?;
    let cx = Cx { file };
    let map = cx.map(&root, "firmware.yaml")?;
    keys::check(file, "", map, keys::TOP)?;
    let req = |k: &str, hint: &str| cx.required(map, root.pos, "", k, hint);
    let v = req("firmware", "Write `firmware: v1`.")?;
    cx.word(v, "firmware", &["v1"])?;
    let name = cx.word(
        req("name", "Write the project's name, such as blink.")?,
        "name",
        &[],
    )?;
    let n = req("name", "")?;
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        || name.starts_with(|c: char| c.is_ascii_digit())
    {
        return Err(cx.bad(
            n,
            "name",
            "lower-case letters, digits and _, not starting with a digit",
        ));
    }
    let device_service =
        find(map, "device_service").map_or(Ok(false), |n| cx.flag(n, "device_service"))?;
    let proto = match find(map, "proto") {
        None if device_service => "", // only the standard service
        _ => cx.word(
            req("proto", "Write the path of the project's proto file.")?,
            "proto",
            &[],
        )?,
    };
    let language = match find(map, "language") {
        Some(n) if cx.word(n, "language", &["c", "cpp"])? == "c" => Language::C,
        _ => Language::Cpp,
    };
    let at = map
        .iter()
        .find(|e| e.key == "build")
        .map_or(root.pos, |e| e.pos);
    let build = build(
        &cx,
        at,
        req(
            "build",
            "Write the build: block (board, framework, transports).",
        )?,
    )?;
    let wiring = cx.map(
        req(
            "wiring",
            "Write the wiring: block, one entry for each part.",
        )?,
        "wiring",
    )?;
    let parts: Vec<_> = wiring
        .iter()
        .map(|e| part(&cx, e))
        .collect::<Result<_, _>>()?;
    let claim = crate::claim::read(&cx, map, &parts)?;
    let mut settings = Vec::new();
    for e in find(map, "settings").map_or(Ok(&[][..]), |n| cx.map(n, "settings"))? {
        let v = cx.number(&e.node, &format!("settings.{}", e.key), "a whole number")?;
        settings.push(Setting {
            name: e.key.clone(),
            default: cx.at(v, &e.node),
        });
    }
    for (k, known) in [
        ("power", keys::POWER),
        ("beacon", keys::BEACON),
        ("link", keys::LINK),
    ] {
        if let Some(n) = find(map, k) {
            plain_block(&cx, cx.map(n, k)?, k, known)?;
        }
    }
    let sw =
        |k: &str, f: &dyn Fn(&Node) -> Result<bool, Error>| match map.iter().find(|e| e.key == k) {
            Some(e) => f(&e.node).map(|v| cx.at(v, &e.node)),
            None => Ok(At {
                value: false,
                at: cx.loc(root.pos),
            }),
        };
    let pins = |n: &Node| Ok(cx.word(n, "pins", &["wired", "open"])? == "open");
    let switches = Switches {
        dev_open_radio: sw("dev_open_radio", &|n| cx.flag(n, "dev_open_radio"))?,
        dev_identity: sw("dev_identity", &|n| cx.flag(n, "dev_identity"))?,
        pins_open: sw("pins", &pins)?,
    };
    Ok(Wiring {
        file: file.into(),
        name: name.into(),
        proto: proto.into(),
        language,
        build,
        parts,
        claim,
        settings,
        switches,
        find: crate::read_find::read(&cx, map)?,
        device_service,
    })
}
