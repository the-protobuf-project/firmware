//! The frameworks that firmware.yaml may name, and what is special to Arduino:
//! the list `libraries:`, and the names that Arduino's own headers take.
//!
//! The sketch NAME.ino is compiled with Arduino.h in front of everything, so a
//! part or a project with the name of one of its macros or functions breaks.

use crate::arduino_names;
use crate::error::Error;
use crate::model::{At, Build, Part};
use crate::names::{self, Kind};
use crate::read_cx::{Cx, find};
use crate::yaml::{Entry, Value};

/// ESP-IDF, the first framework.
pub const ESP_IDF: &str = "esp-idf";
/// Arduino, with the core of Espressif for its chips.
pub const ARDUINO: &str = "arduino";
/// A build for the computer itself.
pub const HOST: &str = "host";

/// The transport over the chip's own USB socket.
const USB: &str = "usb";

/// True when Link runs over the chip's own USB socket.
pub(crate) fn usb(b: &Build) -> bool {
    b.transports.iter().any(|t| t.value == USB)
}

/// The one board with an Arduino build.
const ARDUINO_BOARD: &str = "esp32s3";

/// The names of the libraries that fw itself lays out beside those of the owner.
fn ours(name: &str, project: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == "nanopb" || n.starts_with("tpp_") || n == format!("{project}_messages")
}

/// Refuses a framework that is not known, a board that has no Arduino build, and `usb` or `bluetooth` where it cannot work.
pub(crate) fn check(b: &Build) -> Result<(), Error> {
    let bad = |v: &At<String>, path: &str, want: &str| {
        Err(Error::BadValue {
            at: v.at.clone(),
            path: path.into(),
            want: want.into(),
            got: v.value.clone(),
        })
    };
    let alone = [USB, crate::bluetooth::BLUETOOTH];
    if let Some(t) = b
        .transports
        .iter()
        .find(|t| alone.contains(&t.value.as_str()))
        && (b.transports.len() > 1
            || !(b.framework.value == ESP_IDF || (b.framework.value == ARDUINO && t.value == USB))
            || b.board.value != ARDUINO_BOARD)
    {
        let with = if t.value == USB {
            "esp-idf or arduino"
        } else {
            "esp-idf"
        };
        return bad(
            t,
            "build.transports",
            &format!(
                "used alone, on the board esp32s3 with the framework {with}, when it is {}",
                t.value
            ),
        );
    }
    match b.framework.value.as_str() {
        ESP_IDF | HOST => Ok(()),
        ARDUINO if b.board.value == ARDUINO_BOARD => Ok(()),
        ARDUINO => bad(
            &b.board,
            "build.board",
            "esp32s3 when the framework is arduino (it is the one board with an Arduino build)",
        ),
        _ => bad(
            &b.framework,
            "build.framework",
            "a framework that the generator knows: esp-idf, arduino or host (a build for the computer)",
        ),
    }
}

/// Refuses the names that Arduino.h takes, in a project for Arduino.
pub(crate) fn names(b: &Build, project: &At<String>, parts: &[Part]) -> Result<(), Error> {
    if b.framework.value != ARDUINO {
        return Ok(());
    }
    let refuse = |at: &crate::error::Loc, path: String, got: &str| {
        Err(Error::BadValue {
            at: at.clone(),
            path,
            want: "another name with the framework arduino: Arduino uses this one itself".into(),
            got: got.into(),
        })
    };
    if arduino_names::namespace(&project.value) {
        return refuse(&project.at, "name".into(), &project.value);
    }
    match parts
        .iter()
        .find(|p| arduino_names::replaced(&p.name.replace('-', "_")))
    {
        Some(p) => refuse(&p.at, format!("wiring.{}", p.name), &p.name),
        None => Ok(()),
    }
}

/// Refuses a proto package with a word that Arduino.h takes, in a project for Arduino: the package is the C++ namespace of the messages.
pub(crate) fn package(framework: &str, file: &str, package: &str) -> Result<(), String> {
    match arduino_names::in_package(package).filter(|_| framework == ARDUINO) {
        Some(w) => Err(format!(
            "{file}: the package `{package}` cannot be used with the framework arduino: `{w}` would be a C++ namespace, and Arduino uses this name itself. Choose another word, such as my_{w}, and change `proto:` of firmware.yaml when the file moves."
        )),
        None => Ok(()),
    }
}

/// Reads `libraries:`, the Arduino libraries of the project; empty when the key is not there.
pub(crate) fn libraries(
    cx: &Cx,
    map: &[Entry],
    b: &Build,
    project: &str,
) -> Result<Vec<At<String>>, Error> {
    let Some(n) = find(map, "libraries") else {
        return Ok(Vec::new());
    };
    if b.framework.value != ARDUINO {
        return Err(Error::Syntax {
            at: cx.loc(n.pos),
            why: format!(
                "libraries is a list of Arduino libraries, and they build only with Arduino; build.framework is `{}`. Write `framework: arduino`, or take the list out.",
                b.framework.value
            ),
        });
    }
    let Value::List(items) = &n.value else {
        return Err(cx.bad(
            n,
            "libraries",
            "a list of Arduino library names on one line, such as [Preferences, WiFi]",
        ));
    };
    let mut out: Vec<At<String>> = Vec::new();
    for i in items {
        let name = cx.word(i, "libraries", &[])?;
        if let Some(e) = names::check(Kind::Word, &cx.loc(i.pos), "libraries", name) {
            return Err(e);
        }
        if ours(name, project) {
            return Err(cx.bad(
                i,
                "libraries",
                "a library of your own choice; fw adds nanopb, the tpp_ libraries and the messages of the project by itself",
            ));
        }
        // A disk of a Mac or of Windows takes two names that differ only in capitals for one folder.
        if out.iter().any(|o| o.value.eq_ignore_ascii_case(name)) {
            return Err(cx.bad(i, "libraries", "a list that names each library once"));
        }
        out.push(cx.at(name.to_owned(), i));
    }
    Ok(out)
}
