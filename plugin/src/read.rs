//! Reads firmware.yaml into the model of model.rs: the shape only (keys, kinds
//! of value). The rules about the wiring are in check.rs.

use crate::config::Config;
use crate::error::Error;
use crate::keys;
use crate::model::{At, Language, Setting, Switches, Wiring};
use crate::names::{self, Kind};
use crate::read_build::build;
use crate::read_cx::{Cx, find, plain_block};
use crate::read_part::part;
use crate::yaml::{self, Node};

/// Reads firmware.yaml text of a project without config/. file names it in the messages.
pub fn read(file: &str, text: &str) -> Result<Wiring, Error> {
    read_with(file, text, None)
}

/// Reads firmware.yaml text, beside the ini files of config/ when the project has them.
pub fn read_with(file: &str, text: &str, config: Option<Config>) -> Result<Wiring, Error> {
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
    if let Some(e) = names::check(Kind::Project, &cx.loc(n.pos), "name", name) {
        return Err(e);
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
    if !proto.is_empty() {
        let pn = req("proto", "")?;
        if let Some(e) = names::path_error(&cx.loc(pn.pos), "proto", proto) {
            return Err(e);
        }
    }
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
        config.is_some(),
    )?;
    crate::framework::check(&build)?;
    let libraries = crate::framework::libraries(&cx, map, &build, name)?;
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
    crate::names::same_identifier(&parts)?;
    crate::framework::names(&build, &cx.at(name.to_owned(), n), &parts)?;
    let claim = crate::claim::read(&cx, map, &parts)?;
    let encryption = crate::encryption::read(&cx, map, &build, config.is_some())?;
    crate::settings_service::check(&cx, map, device_service)?;
    let mut settings = Vec::new();
    for e in find(map, "settings").map_or(Ok(&[][..]), |n| cx.map(n, "settings"))? {
        if let Some(err) = names::check(
            Kind::Setting,
            &cx.loc(e.pos),
            &format!("settings.{}", e.key),
            &e.key,
        ) {
            return Err(err);
        }
        let path = format!("settings.{}", e.key);
        let word = cx.scalar(&e.node, &path)?;
        let flag = !word.quoted && matches!(word.text.as_str(), "true" | "false");
        let v = if flag {
            i64::from(word.text == "true")
        } else {
            cx.number(&e.node, &path, "a whole number, or true or false")?
        };
        settings.push(Setting {
            name: e.key.clone(),
            default: cx.at(v, &e.node),
            flag,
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
    let gateway = sw("gateway", &|n| cx.flag(n, "gateway"))?;
    let wiring = Wiring {
        file: file.into(),
        name: name.into(),
        proto: proto.into(),
        language,
        build,
        parts,
        claim,
        encryption,
        settings,
        switches,
        find: crate::read_find::read(&cx, map)?,
        device_service,
        libraries,
        gateway,
        config,
    };
    crate::emit_gateway::check(&wiring)?;
    crate::config_check::fits(&wiring, find(map, "find").map(|n| cx.loc(n.pos)))?;
    crate::bluetooth::check(wiring, &cx.at(name.to_owned(), n))
}
