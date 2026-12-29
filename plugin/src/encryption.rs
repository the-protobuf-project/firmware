//! `encryption:`: Link's own protection of the link, with one pre-shared key.
//!
//! This file is the one place that decides whether it is on. Without the folder
//! config/, `read` fills `Wiring::encryption`, and the build learns it from the
//! generated file `gen/firmware/encryption.cmake`, which is there only when it is
//! on. With config/, config/encryption.ini decides: that file is always there and
//! asks the value of the build, so gen/ is the same for both (`add_switch`). The key itself is never in a generated file: the build takes
//! it from `link-key.local` (firmware/crypto/encryption.cmake in runtime-cpp).

use crate::claim::swap;
use crate::error::Error;
use crate::framework::ARDUINO;
use crate::keys;
use crate::model::{At, Build, Wiring};
use crate::read_cx::{Cx, find};
use crate::yaml::Entry;

/// The file that tells the build.
pub const MARKER: &str = "gen/firmware/encryption.cmake";

/// True when Link protects the link of this project.
pub fn is_on(w: &Wiring) -> bool {
    let ini = |c: &crate::config::Config| c.get("encryption", "enabled") == "yes";
    w.encryption.is_some() || w.config.as_ref().is_some_and(ini)
}

/// Reads the block; None when the file has none. A project with config/ may not have it: ini is true then.
pub(crate) fn read(
    cx: &Cx,
    map: &[Entry],
    build: &Build,
    ini: bool,
) -> Result<Option<At<u8>>, Error> {
    let Some(n) = find(map, "encryption") else {
        return Ok(None);
    };
    if ini {
        return Err(Error::BadValue {
            at: cx.loc(n.pos),
            path: "encryption".into(),
            want: "left out: config/encryption.ini says whether the link is encrypted, and the number of the key".into(),
            got: "a block of keys".into(),
        });
    }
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

/// The same file in a project with config/: the build decides.
pub(crate) fn marker_switch(head: &str) -> String {
    format!(
        "{head}\n\n# config/encryption.ini says whether encryption is on, and the build hands it over. runtime-cpp's firmware/crypto/encryption.cmake reads this: with yes it builds Link with its protection and adds the key.\nif(TPP_CFG_ENCRYPTION_ENABLED STREQUAL \"yes\")\n  set(TPP_FW_ENCRYPTION ON)\nendif()\n"
    )
}

/// What NAME.app.hpp of a project with config/ has in front of LinkConfig.
const SECURITY: &str = "#if TPP_LINK_SECURITY
/// The key of the link: its number from config/encryption.ini, and 32 bytes that the build takes from link-key.local. Whoever can read the flash of the device can read them.
inline constexpr tpp::fw::LinkKey kLinkKey{.id = TPP_FW_LINK_KEY_ID, .bytes = tpp_fw_link_key};
#endif

/// Link's own protection with the key of this device; empty when config/encryption.ini says enabled = no.
inline tpp::link::Security LinkSecurity() {
#if TPP_LINK_SECURITY
  return tpp::fw::Encrypted(kLinkKey);
#else
  return {};
#endif
}

";

/// Lets the build turn the protection on in the text of NAME.app.hpp: the text is the same for both values of config/encryption.ini.
pub(crate) fn add_switch(mut text: String) -> Result<String, String> {
    let t = &mut text;
    let include = "#include \"tpp/firmware.hpp\"\n";
    let more = "#if TPP_LINK_SECURITY  // config/encryption.ini: enabled = yes\n#include \"firmware_build.h\"  // TPP_FW_LINK_KEY_ID\n#include \"tpp/firmware/encryption.hpp\"\n#endif\n";
    swap(t, include, &format!("{include}{more}"))?;
    let limits = ", .secure = TPP_LINK_SECURITY != 0};\nstatic_assert(";
    swap(t, "};\nstatic_assert(", limits)?;
    let know = "/// What Link needs to know about this side:";
    swap(t, know, &format!("{SECURITY}{know}"))?;
    let codecs = ".codecs = {tpp::link::Codec::Protobuf}";
    let secure = format!("{codecs}, .security = LinkSecurity()}}");
    swap(t, &format!("{codecs}}}"), &secure)?;
    Ok(text)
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
