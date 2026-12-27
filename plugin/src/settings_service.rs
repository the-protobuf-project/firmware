//! The settings need the standard service: a host changes them with its commands.
//! Without `device_service: true` a block `settings:` in firmware.yaml is an error,
//! because its defaults would do nothing. A message `Settings` in the proto is no
//! error: the name is not ours, and the product may use it in its own service. The
//! application base then says that it is an ordinary message.

use crate::claim::swap;
use crate::error::Error;
use crate::read_cx::Cx;
use crate::yaml::Entry;
use kiln_abi::irv1;

/// Refuses the block settings: of a firmware.yaml that has no standard service.
pub(crate) fn check(cx: &Cx, map: &[Entry], device_service: bool) -> Result<(), Error> {
    match map.iter().find(|e| e.key == "settings") {
        Some(e) if !device_service => Err(Error::MissingKey {
            at: cx.loc(e.pos),
            path: "device_service".into(),
            hint: "The block settings: does nothing without it. Write `device_service: true`, or remove the block.".into(),
        }),
        _ => Ok(()),
    }
}

/// The message Settings of the proto, if it has one.
pub(crate) fn message(file: &irv1::File) -> Option<&irv1::Message> {
    file.messages
        .iter()
        .find(|m| m.node.name.rsplit('.').next() == Some("Settings"))
}

/// Says in the text of NAME.app.hpp that the message Settings makes no settings here.
pub(crate) fn note(mut text: String, proto: &str) -> Result<String, String> {
    let base = "/// The base of the owner's App.\n";
    let said = format!(
        "{base}/// The message Settings of {proto} is an ordinary message here: firmware.yaml has no `device_service: true`, so the device keeps no settings and no host can change one.\n"
    );
    swap(&mut text, base, &said)?;
    Ok(text)
}
