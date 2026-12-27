//! Writes the files of a plan: a C and C++ header, a plist fragment, a Swift
//! file and a Kotlin file. It decides nothing: every value comes from the Plan.

use crate::find_plan::{MAX_BYTES, Plan, SERVICE_ID};
use std::fmt::Write;

/// Writes bytes as "0x02, 0x01".
fn hex(b: &[u8]) -> String {
    let v: Vec<String> = b.iter().map(|x| format!("0x{x:02X}")).collect();
    v.join(", ")
}

/// Returns the project name in camel case followed by Find: blink_x becomes BlinkXFind.
pub fn type_name(project: &str) -> String {
    let mut out = String::new();
    for word in project.split('_').filter(|w| !w.is_empty()) {
        let mut c = word.chars();
        out.extend(c.next().map(|f| f.to_ascii_uppercase()));
        out.push_str(c.as_str());
    }
    out + "Find"
}

/// Writes one array of the header, a line for each part.
fn array(out: &mut String, name: &str, parts: &[(&str, Vec<u8>)]) {
    let _ = writeln!(
        out,
        "static const uint8_t TPP_FW_FIND_UNUSED_ {name}[] = {{"
    );
    for (label, bytes) in parts {
        let _ = writeln!(out, "    {},  // {label}", hex(bytes));
    }
    out.push_str("};\n");
}

/// Returns NAME.find.h, for C and C++.
pub fn header(p: &Plan, head: &str) -> String {
    let guard = format!("{}_FIND_H_", p.project.to_uppercase());
    let mut o = format!("{head}\n\n#ifndef {guard}\n#define {guard}\n\n#include <stdint.h>\n\n");
    o.push_str("/// Keeps a compiler from warning that a table is unused in a file that includes this header but sends only the other one.\n#if defined(__GNUC__) || defined(__clang__)\n#define TPP_FW_FIND_UNUSED_ __attribute__((unused))\n#else\n#define TPP_FW_FIND_UNUSED_\n#endif\n");
    o.push_str("/// The most bytes an advertisement or a scan response may hold.\n#define TPP_FW_FIND_MAX_BYTES ");
    let _ = writeln!(o, "{MAX_BYTES}");
    let _ = write!(
        o,
        "/// The service id that the phone apps search for.\n#define TPP_FW_FIND_SERVICE_ID \"{SERVICE_ID}\"\n"
    );
    let _ = write!(
        o,
        "/// The name phones see, sent in the scan response.\n#define TPP_FW_FIND_NAME \"{}\"\n\n",
        p.name
    );
    o.push_str("/// The advertisement, to give to the Bluetooth stack as it is.\n");
    array(&mut o, "tpp_fw_find_adv", &p.adv_parts);
    o.push_str("/// The scan response, to give to the Bluetooth stack as it is.\n");
    array(&mut o, "tpp_fw_find_scan_rsp", &p.rsp_parts);
    o.push_str("\n#ifdef __cplusplus\n#define TPP_FW_FIND_CHECK_(c, m) static_assert(c, m)\n#else\n#define TPP_FW_FIND_CHECK_(c, m) _Static_assert(c, m)\n#endif\n");
    o.push_str("TPP_FW_FIND_CHECK_(sizeof(tpp_fw_find_adv) <= TPP_FW_FIND_MAX_BYTES, \"the advertisement does not fit in 31 bytes\");\n");
    o.push_str("TPP_FW_FIND_CHECK_(sizeof(tpp_fw_find_scan_rsp) <= TPP_FW_FIND_MAX_BYTES, \"the scan response does not fit in 31 bytes\");\n");
    let _ = write!(o, "\n#endif  // {guard}\n");
    o
}

/// Turns the header comment (lines that start with //) into one XML comment.
fn xml_comment(head: &str) -> String {
    let lines: Vec<&str> = head
        .lines()
        .map(|l| l.trim_start_matches("//").trim())
        .collect();
    format!(
        "<!-- {} -->",
        lines
            .join("\n     ")
            .replace("\n     \n", "\n\n")
            .replace("--", "- -")
    )
}

/// Returns NAME.find.plist: keys to paste into the iPhone app's Info.plist.
pub fn plist(p: &Plan, head: &str) -> String {
    let mut o = format!("{}\n", xml_comment(head));
    o.push_str("<!-- Paste these keys into the top-level dict of Info.plist. The app's search must match them, or the app crashes. -->\n");
    o.push_str(
        "<key>NSAccessorySetupKitSupports</key>\n<array>\n\t<string>Bluetooth</string>\n</array>\n",
    );
    let _ = write!(
        o,
        "<key>NSAccessorySetupBluetoothServices</key>\n<array>\n\t<string>{SERVICE_ID}</string>\n</array>\n"
    );
    let _ = write!(
        o,
        "<key>NSAccessorySetupBluetoothNames</key>\n<array>\n\t<string>{}</string>\n</array>\n",
        p.name
    );
    o
}

/// Returns NAME.find.swift: the constants the iPhone app searches by.
pub fn swift(p: &Plan, head: &str) -> String {
    format!(
        "{head}\n\n/// What the iPhone app searches for to find {n}. Constants only.\npublic enum {t} {{\n    /// The Bluetooth service id of the board.\n    public static let serviceId = \"{SERVICE_ID}\"\n    /// The name the board sends in its scan response.\n    public static let name = \"{n}\"\n}}\n",
        n = p.name,
        t = type_name(&p.project)
    )
}

/// Returns NAME.find.kt: the constants the Android app searches by.
pub fn kotlin(p: &Plan, head: &str) -> String {
    format!(
        "{head}\n\n/** What the Android app searches for to find {n}. Constants only. */\nobject {t} {{\n    /** The Bluetooth service id of the board. */\n    const val SERVICE_ID = \"{SERVICE_ID}\"\n\n    /** The name the board sends in its scan response. */\n    const val NAME = \"{n}\"\n}}\n",
        n = p.name,
        t = type_name(&p.project)
    )
}

/// Returns the files of a plan as (path, text). stem is gen/firmware/NAME.
pub fn files(p: &Plan, stem: &str, head: &str) -> Vec<(String, String)> {
    let mut v = vec![(format!("{stem}.find.h"), header(p, head))];
    if p.apple {
        v.push((format!("{stem}.find.plist"), plist(p, head)));
        v.push((format!("{stem}.find.swift"), swift(p, head)));
    }
    if p.android {
        v.push((format!("{stem}.find.kt"), kotlin(p, head)));
    }
    v
}
