//! The frameworks that firmware.yaml may name, and what is special to Arduino:
//! the list `libraries:`, and the names that Arduino's own headers take.
//!
//! The sketch NAME.ino is compiled with Arduino.h in front of everything, so a
//! part or a project with the name of one of its macros or functions breaks.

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

/// The one board with an Arduino build.
const ARDUINO_BOARD: &str = "esp32s3";

/// The macros of Arduino.h without arguments that a part could be called, and its object Serial (a macro of the core of Espressif).
const MACROS: &[&str] = &[
    "ANALOG",
    "BIN",
    "BOOT_PIN",
    "BUILTIN_LED",
    "CHANGE",
    "DEC",
    "DEFAULT",
    "DISABLED",
    "DISPLAY",
    "EULER",
    "EXTERNAL",
    "FALLING",
    "FSPI",
    "F_CPU",
    "HALF_PI",
    "HEX",
    "HIGH",
    "HSPI",
    "INPUT",
    "INPUT_PULLDOWN",
    "INPUT_PULLUP",
    "LED_BUILTIN",
    "LOW",
    "LSBFIRST",
    "MSBFIRST",
    "OCT",
    "ONHIGH",
    "ONLOW",
    "OPEN_DRAIN",
    "OUTPUT",
    "OUTPUT_OPEN_DRAIN",
    "PI",
    "PIN_RGB_LED",
    "PULLDOWN",
    "PULLUP",
    "RGB_BRIGHTNESS",
    "RGB_BUILTIN",
    "RISING",
    "SERIAL",
    "Serial",
    "TWO_PI",
    "basename",
];

/// The functions and types of Arduino.h, beside which a project of such a name would be a namespace, and the folders of a sketchbook.
const GLOBALS: &[&str] = &[
    "bit",
    "boolean",
    "byte",
    "constrain",
    "delay",
    "digital",
    "cache",
    "downloads",
    "hardware",
    "init",
    "libraries",
    "out",
    "loop",
    "map",
    "micros",
    "millis",
    "random",
    "setup",
    "tone",
    "word",
    "yield",
];

/// The names of the libraries that fw itself lays out beside those of the owner.
fn ours(name: &str, project: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == "nanopb" || n.starts_with("tpp_") || n == format!("{project}_messages")
}

/// Refuses a framework that is not known, and a board that has no Arduino build.
pub(crate) fn check(b: &Build) -> Result<(), Error> {
    let bad = |v: &At<String>, path: &str, want: &str| {
        Err(Error::BadValue {
            at: v.at.clone(),
            path: path.into(),
            want: want.into(),
            got: v.value.clone(),
        })
    };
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
    if GLOBALS.contains(&project.value.as_str()) {
        return refuse(&project.at, "name".into(), &project.value);
    }
    match parts
        .iter()
        .find(|p| MACROS.contains(&p.name.replace('-', "_").as_str()))
    {
        Some(p) => refuse(&p.at, format!("wiring.{}", p.name), &p.name),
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
