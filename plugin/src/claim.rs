//! The claim: the line `claim: PART` of firmware.yaml, and what it adds to the
//! application base. Without the line the output is what it was.
//!
//! The claim is a flag and no protection: it has no secret. A device with the
//! line waits, outputs safe, until a host sends the command claim; holding the
//! button PART gives the claim up.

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
fn swap(text: &mut String, from: &str, to: &str) -> Result<(), String> {
    if text.matches(from).count() != 1 {
        return Err(format!(
            "claim: the application base does not have `{}` exactly once.",
            from.trim()
        ));
    }
    *text = text.replacen(from, to, 1);
    Ok(())
}

/// Adds the claim to the text of NAME.app.hpp. service is the project's service, button the member of Parts.
pub fn add(mut text: String, service: &str, button: &str) -> Result<String, String> {
    let t = &mut text;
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
    let parts = "  Parts parts;  ///< The parts, for the owner's methods.\n";
    swap(
        t,
        parts,
        &format!(
            "{parts}  tpp::fw::Store store;  ///< Values that survive a restart.\n  tpp::fw::Claim claim{{store, parts.{button}}};  ///< The claim: a flag and no protection. Holding the part \"{button}\" gives it up.\n"
        ),
    )?;
    let wired = "    return st;\n  }\n";
    swap(t, wired, &format!("    runner.claim_by(claim);\n{wired}"))?;
    let bound = "    return st ? this->bind_runner(conn, runner) : st;\n";
    swap(
        t,
        bound,
        &format!("    if (st) st = tpp::fw::ServeClaim(conn, claim, runner);\n{bound}"),
    )?;
    Ok(text)
}
