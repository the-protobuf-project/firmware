//! The claim: the line `claim: PART` of firmware.yaml, and what it adds to the
//! application base. Without the line the output is what it was.
//!
//! The claim is a flag and no protection: it has no secret. A device with the
//! line waits, outputs safe, until a host sends the command claim; holding the
//! button PART gives the claim up.

use crate::emit_model::Proj;
use crate::error::Error;
use crate::model::{At, Part, Role};
use crate::read_cx::{Cx, find};
use crate::yaml::Entry;

/// What to write at claim:.
const WANT: &str = "the name of a wired button (holding it gives the claim up), or false";

/// Reads the key claim: of the top of the file: the button's name, or None when it is off.
pub(crate) fn read(cx: &Cx, map: &[Entry], parts: &[Part]) -> Result<Option<At<String>>, Error> {
    let Some(n) = find(map, "claim") else {
        return Ok(None);
    };
    let word = cx.scalar(n, "claim")?;
    if word.text == "false" && !word.quoted {
        return Ok(None);
    }
    if parts
        .iter()
        .any(|p| p.name == word.text && p.role == Role::Input)
    {
        return Ok(Some(cx.at(word.text.clone(), n)));
    }
    Err(cx.bad(n, "claim", WANT))
}

/// Replaces the one place where from stands; an error when it is not there exactly once.
pub(crate) fn swap(text: &mut String, from: &str, to: &str) -> Result<(), String> {
    if text.matches(from).count() != 1 {
        return Err(format!(
            "the application base does not have `{}` exactly once.",
            from.trim()
        ));
    }
    *text = text.replacen(from, to, 1);
    Ok(())
}

/// Adds the claim to the text of NAME.app.hpp; button is the member of Parts. A device with the
/// standard service answers the command claim there; any other gets the handler of that one command.
pub fn add(mut text: String, p: &Proj, button: &str) -> Result<String, String> {
    let t = &mut text;
    if p.device {
        swap(
            t,
            "#include \"tpp/firmware.hpp\"\n",
            "#include \"tpp/firmware.hpp\"\n#include \"tpp/firmware/claim.hpp\"\n",
        )?;
    } else {
        add_handler(t, &p.service)?;
    }
    let parts = "  Parts parts;  ///< The parts, for the owner's methods.\n";
    swap(
        t,
        parts,
        &format!(
            "{parts}  tpp::fw::Store store;  ///< Values that survive a restart.\n  tpp::fw::Claim claim{{store, parts.{button}}};  ///< The claim: a flag and no protection. Holding the part \"{button}\" gives it up.\n"
        ),
    )?;
    let wired = "    return st;\n  }\n";
    let served = if p.device {
        "    device.claim_by(claim);\n"
    } else {
        ""
    };
    swap(
        t,
        wired,
        &format!("    runner.claim_by(claim);\n{served}{wired}"),
    )?;
    Ok(text)
}

/// Adds the handler of the command claim, for a device without the standard service.
fn add_handler(t: &mut String, service: &str) -> Result<(), String> {
    swap(
        t,
        "#include <cstring>\n",
        "#include <algorithm>\n#include <cstdint>\n#include <cstring>\n",
    )?;
    swap(
        t,
        "#include \"tpp/firmware.hpp\"\n",
        "#include \"tpp/firmware.hpp\"\n#include \"tpp/firmware/claim_serve.hpp\"\n",
    )?;
    let max = format!("link::{service}::kMaxMessage");
    swap(
        t,
        &format!(".max_message = {max},"),
        &format!(".max_message = std::max<std::uint32_t>({max}, tpp::fw::kClaimMaxMessage),"),
    )?;
    let handlers = format!(".handlers = link::{service}::kHandlersNeeded");
    swap(
        t,
        &format!("{handlers},"),
        &format!("{handlers} + tpp::fw::kClaimHandlers,"),
    )?;
    let bound = "    return st ? this->bind_runner(conn, runner) : st;\n";
    swap(
        t,
        bound,
        &format!("    if (st) st = tpp::fw::ServeClaim(conn, claim, runner);\n{bound}"),
    )
}
