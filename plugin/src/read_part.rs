//! Reads one part of the wiring: block of firmware.yaml.

use crate::error::Error;
use crate::keys;
use crate::model::{At, Level, Part, Pin, Role};
use crate::names::{self, Kind};
use crate::read_cx::{Cx, find};
use crate::yaml::Entry;

/// Reads one part of the wiring: block.
pub(crate) fn part(cx: &Cx, e: &Entry) -> Result<Part, Error> {
    let path = format!("wiring.{}", e.key);
    if let Some(err) = names::check(Kind::Part, &cx.loc(e.pos), &path, &e.key) {
        return Err(err);
    }
    let map = cx.map(&e.node, &path)?;
    keys::check(cx.file, &path, map, keys::PART)?;
    let ty = cx.required(
        map,
        e.pos,
        &format!("{path}."),
        "part",
        "Write the part type: led, output, dimmer, button, input, analog or distance.",
    )?;
    let part_type = cx.word(
        ty,
        &format!("{path}.part"),
        &[
            "led", "output", "dimmer", "button", "input", "analog", "distance",
        ],
    )?;
    let role = match part_type {
        "led" | "output" | "dimmer" => Role::Output,
        "button" | "input" => Role::Input,
        _ => Role::Sensor, // analog and distance
    };
    let get = |k: &str| find(map, k).map(|n| (n, format!("{path}.{k}")));
    let pin = get("pin").map(|(n, p)| -> Result<_, Error> {
        let s = cx.scalar(n, &p)?;
        if s.text == "unknown" && !s.quoted {
            return Ok(cx.at(Pin::Unknown, n));
        }
        match cx.number(n, &p, "a GPIO number from 0 to 63, or `unknown`")? {
            v @ 0..=63 => Ok(cx.at(Pin::Number(v as u32), n)),
            _ => Err(cx.bad(n, &p, "a GPIO number from 0 to 63, or `unknown`")),
        }
    });
    let level =
        |k: &str, a: &str, b: &str, default: Option<Level>| -> Result<Option<At<Level>>, Error> {
            match get(k) {
                Some((n, p)) => Ok(Some(cx.at(
                    if cx.word(n, &p, &[a, b])? == a {
                        Level::High
                    } else {
                        Level::Low
                    },
                    n,
                ))),
                None => Ok(default.map(|d| At {
                    value: d,
                    at: cx.loc(e.node.pos),
                })),
            }
        };
    let safe =
        get("safe").map(|(n, p)| cx.word(n, &p, &["on", "off"]).map(|w| cx.at(w == "on", n)));
    let hold = get("max_hold_ms").map(|(n, p)| {
        let v = cx.number(n, &p, "a number of milliseconds")?;
        u32::try_from(v)
            .map(|v| cx.at(v, n))
            .map_err(|_| cx.bad(n, &p, "a number of milliseconds"))
    });
    let number = |k: &str, want: &str| {
        get(k).map(|(n, p)| {
            let v = cx.number(n, &p, want)?;
            u32::try_from(v)
                .ok()
                .filter(|v| *v > 0)
                .map(|v| cx.at(v, n))
                .ok_or_else(|| cx.bad(n, &p, want))
        })
    };
    let pull = get("pull").map(|(n, p)| {
        cx.word(n, &p, &["up", "down", "none"])
            .map(|w| cx.at(w.to_owned(), n))
    });
    let nl = get("needs_link").map(|(n, p)| cx.flag(n, &p).map(|v| cx.at(v, n)));
    Ok(Part {
        name: e.key.clone(),
        at: cx.loc(e.pos),
        part_type: part_type.into(),
        role,
        kind: get("kind")
            .map(|(n, p)| cx.word(n, &p, &[]).map(|w| cx.at(w.to_owned(), n)))
            .transpose()?,
        pin: pin.transpose()?,
        active: level("active", "high", "low", Some(Level::High))?.map_or(Level::High, |l| l.value),
        safe: safe.transpose()?,
        external_pull: level("external_pull", "up", "down", None)?,
        needs_link: nl.transpose()?.unwrap_or_else(|| At {
            value: false,
            at: cx.loc(e.pos),
        }),
        max_hold_ms: hold.transpose()?,
        pull: pull.transpose()?,
        debounce_ms: number("debounce_ms", "a number of milliseconds, above 0").transpose()?,
        pwm_hz: number("pwm_hz", "a frequency in Hz, above 0").transpose()?,
    })
}
