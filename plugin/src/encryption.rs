//! `encryption:`: Link's own protection of the link, with one pre-shared key.
//!
//! This file is the one place that decides whether it is on: `read` fills
//! `Wiring::encryption`, and everything else asks that field. A build learns it
//! from the generated file `gen/firmware/encryption.cmake`, which is there only
//! when it is on. The key itself is never in a generated file: the build takes
//! it from `link-key.local` (firmware/crypto/encryption.cmake in runtime-cpp).

use crate::claim::swap;
use crate::error::Error;
use crate::framework::ARDUINO;
use crate::keys;
use crate::model::{At, Build};
use crate::read_cx::{Cx, find};
use crate::yaml::Entry;

/// The file that tells the build.
pub const MARKER: &str = "gen/firmware/encryption.cmake";

/// Reads the block; None when the file has none.
pub(crate) fn read(cx: &Cx, map: &[Entry], build: &Build) -> Result<Option<At<u8>>, Error> {
    let Some(n) = find(map, "encryption") else {
        return Ok(None);
    };
    const PATH: &str = "encryption.key_id";
    let want = "a whole number from 0 to 255";
    let block = cx.map(n, "encryption")?;
    keys::check(cx.file, "encryption", block, keys::ENCRYPTION)?;
    let id = cx.required(
        block,
        n.pos,
        "encryption.",
        "key_id",
        "Write the number of the key, 0 to 255; the phone or computer must use the same.",
    )?;
    let number = u8::try_from(cx.number(id, PATH, want)?).map_err(|_| cx.bad(id, PATH, want))?;
    if build.framework.value == ARDUINO {
        return Err(Error::BadValue {
            at: build.framework.at.clone(),
            path: "build.framework".into(),
            want: "esp-idf or host with encryption:, which the Arduino build does not have".into(),
            got: ARDUINO.into(),
        });
    }
    Ok(Some(cx.at(number, id)))
}

/// Returns the text of the file that tells the build.
pub(crate) fn marker(head: &str) -> String {
    format!(
        "{head}\n\n# firmware.yaml has encryption on. runtime-cpp's firmware/crypto/encryption.cmake reads this: it builds Link with its protection and adds the key.\nset(TPP_FW_ENCRYPTION ON)\n"
    )
}

/// Turns the protection on in the text of NAME.app.hpp: the buffer in the limits, and the key in the configuration of the link.
pub(crate) fn add(mut text: String, key_id: u8) -> Result<String, String> {
    let t = &mut text;
    swap(
        t,
        "#include \"tpp/firmware.hpp\"\n",
        "#include \"tpp/firmware.hpp\"\n#include \"tpp/firmware/encryption.hpp\"\n",
    )?;
    swap(
        t,
        "};\nstatic_assert(",
        ", .secure = true};\nstatic_assert(",
    )?;
    swap(
        t,
        "/// What Link needs to know about this side:",
        &format!(
            "/// The key of the link: number {key_id}, and 32 bytes that the build takes from link-key.local. Whoever can read the flash of the device can read them.\ninline constexpr tpp::fw::LinkKey kLinkKey{{.id = {key_id}, .bytes = tpp_fw_link_key}};\n\n/// What Link needs to know about this side, with its own protection on:"
        ),
    )?;
    swap(
        t,
        ".codecs = {tpp::link::Codec::Protobuf}}",
        ".codecs = {tpp::link::Codec::Protobuf}, .security = tpp::fw::Encrypted(kLinkKey)}",
    )?;
    Ok(text)
}

/// Corrects what the entry for Bluetooth says about who can use the device; any other entry says nothing about it.
pub(crate) fn entry(text: &str) -> String {
    text.replace(
        "// The connection is not encrypted and nobody is asked who they are: any phone in range can use the service.\n",
        "// Link protects the connection with the key of this device (encryption:): a phone without the key can connect, and Link then opens no session. Bluetooth's own pairing is not used.\n",
    )
}
