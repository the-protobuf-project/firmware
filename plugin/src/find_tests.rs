//! Tests of the find: block. The main one reads every generated file back and
//! fails when two of them disagree about the service id, the name or the bytes.

use crate::emit_run::render_all;
use crate::find_plan::{SERVICE_ID, service_id_bytes};
use std::collections::BTreeMap;

/// The path of a file of this crate.
pub(crate) fn here(p: &str) -> String {
    format!("{}/{p}", env!("CARGO_MANIFEST_DIR"))
}

/// Generates the files of a firmware.yaml, as (file name without folder, text).
pub(crate) fn files_of(wiring: &str) -> Result<BTreeMap<String, String>, String> {
    crate::setup();
    let map = BTreeMap::from([("wiring".to_owned(), here(wiring))]);
    Ok(render_all(&map, None)?
        .into_iter()
        .map(|(n, t)| (n.rsplit('/').next().unwrap_or(&n).to_owned(), t))
        .collect())
}

/// Returns the text between two markers.
fn between<'a>(t: &'a str, a: &str, b: &str) -> &'a str {
    let s = t.find(a).map_or(0, |i| i + a.len());
    let e = t[s..].find(b).map_or(t.len(), |i| s + i);
    &t[s..e]
}

/// Reads the bytes of one array of the header, without its comments.
fn bytes(h: &str, array: &str) -> Vec<u8> {
    let body = between(h, &format!("{array}[] = {{"), "};");
    let no_comments: Vec<&str> = body
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect();
    no_comments
        .join(" ")
        .split(',')
        .filter_map(|x| u8::from_str_radix(x.trim().trim_start_matches("0x"), 16).ok())
        .collect()
}

/// Returns the quoted text after a marker.
fn quoted(t: &str, marker: &str) -> String {
    between(t, &format!("{marker}\""), "\"").to_owned()
}

/// Reads the text between the tags that follow a plist key.
fn plist_string(t: &str, key: &str) -> String {
    between(
        between(t, &format!("<key>{key}</key>"), "</array>"),
        "<string>",
        "</string>",
    )
    .to_owned()
}

/// Reads the files back and says the first place where two of them disagree.
fn agree(f: &BTreeMap<String, String>) -> Result<(), String> {
    let h = &f["blink.find.h"];
    let id = quoted(h, "#define TPP_FW_FIND_SERVICE_ID ");
    let name = quoted(h, "#define TPP_FW_FIND_NAME ");
    let seen = [
        (
            "plist",
            plist_string(&f["blink.find.plist"], "NSAccessorySetupBluetoothServices"),
            plist_string(&f["blink.find.plist"], "NSAccessorySetupBluetoothNames"),
        ),
        (
            "swift",
            quoted(&f["blink.find.swift"], "serviceId = "),
            quoted(&f["blink.find.swift"], "name = "),
        ),
        (
            "kotlin",
            quoted(&f["blink.find.kt"], "SERVICE_ID = "),
            quoted(&f["blink.find.kt"], "NAME = "),
        ),
    ];
    for (who, i, n) in seen {
        if i != id || n != name {
            return Err(format!(
                "{who} says ({i}, {n}) but the header says ({id}, {name})"
            ));
        }
    }
    let adv = bytes(h, "tpp_fw_find_adv");
    let mut want_id = vec![0x11, 0x07];
    want_id.extend(service_id_bytes());
    if adv[..3] != [2, 1, 6] || adv[3..21] != want_id[..] || id != SERVICE_ID {
        return Err("the advertisement does not carry the service id".into());
    }
    let rsp = bytes(h, "tpp_fw_find_scan_rsp");
    if rsp[0] as usize != name.len() + 1 || rsp[1] != 9 || rsp[2..] != *name.as_bytes() {
        return Err("the scan response does not carry the name".into());
    }
    if adv.len() > 31 || rsp.len() > 31 {
        return Err("too long".into());
    }
    Ok(())
}

#[test]
fn every_generated_file_agrees() {
    let f = files_of("testdata/find/firmware.yaml").expect("generates");
    agree(&f).expect("the files agree");
    let adv = bytes(&f["blink.find.h"], "tpp_fw_find_adv");
    assert_eq!(
        adv[21..],
        [0x06, 0x16, 0x2C, 0xFE, 0xDE, 0xC0, 0xDE],
        "Fast Pair data"
    );
    assert_eq!(adv.len(), 28);
    assert!(f["blink.find.swift"].contains("public enum BlinkFind"));
    assert!(f["blink.find.kt"].contains("object BlinkFind"));
}

#[test]
fn the_readback_fails_when_a_file_disagrees() {
    let mut f = files_of("testdata/find/firmware.yaml").expect("generates");
    let swift = f["blink.find.swift"].replace(SERVICE_ID, "00000000-0000-0000-0000-000000000000");
    f.insert("blink.find.swift".into(), swift);
    assert!(agree(&f).expect_err("must fail").starts_with("swift says"));
    let mut f = files_of("testdata/find/firmware.yaml").expect("generates");
    let kt = f["blink.find.kt"].replace("Blink Test", "Other");
    f.insert("blink.find.kt".into(), kt);
    assert!(agree(&f).expect_err("must fail").starts_with("kotlin says"));
}

#[test]
fn the_private_key_is_never_used() {
    let all: String = files_of("testdata/find/firmware.yaml")
        .expect("generates")
        .values()
        .cloned()
        .collect();
    assert!(!all.contains("NOT-A-REAL-KEY"));
    assert!(!all.contains("1234567890"));
}

#[test]
fn without_a_find_block_nothing_is_added() {
    let f = files_of("testdata/blink/firmware.yaml").expect("generates");
    assert_eq!(f.keys().collect::<Vec<_>>(), ["blink.wiring.hpp"]);
}

#[test]
fn a_missing_fast_pair_file_is_a_clear_error() {
    let text = std::fs::read_to_string(here("testdata/find/firmware.yaml"))
        .expect("reads")
        .replace("fast_pair.fake.txt", "missing.local");
    let dir = here("testdata/find");
    let w = crate::read::read(&format!("{dir}/firmware.yaml"), &text).expect("reads");
    let e = crate::find_plan::plan(&w, &format!("{dir}/firmware.yaml")).expect_err("must fail");
    assert!(e.starts_with("find.fast_pair: cannot read"), "{e}");
    assert!(
        e.contains("missing.local") && e.contains("model_id: 0xRRGGBB"),
        "{e}"
    );
}
