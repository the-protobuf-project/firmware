//! Tests that compile the generated files, when the compilers exist on the
//! computer, and that keep the example project's generated files current.

use crate::emit_run::render_all;
use crate::find_tests::{files_of, here};
use std::collections::BTreeMap;

/// Runs a compiler on text; None when the compiler is not installed, else whether it accepted the text.
fn accepts(tool: &str, args: &[&str], text: &str) -> Option<bool> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut c = Command::new(tool)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    c.stdin.take()?.write_all(text.as_bytes()).ok()?;
    let out = c.wait_with_output().ok()?;
    if !out.status.success() {
        eprintln!("{tool}: {}", String::from_utf8_lossy(&out.stderr));
    }
    Some(out.status.success())
}

#[test]
fn the_header_compiles_as_c_and_cpp_and_the_check_works() {
    let h = files_of("testdata/find/firmware.yaml").expect("generates")["blink.find.h"].clone();
    let strict = ["-fsyntax-only", "-Wall", "-Wextra", "-Werror", "-pedantic"];
    let c = [&strict[..], &["-std=c11", "-x", "c", "-"]].concat();
    let cpp = [&strict[..], &["-std=c++20", "-x", "c++", "-"]].concat();
    let h =
        format!("{h}\nint main(void) {{ return tpp_fw_find_adv[0] + tpp_fw_find_scan_rsp[0]; }}\n");
    let small = h.replace("TPP_FW_FIND_MAX_BYTES 31", "TPP_FW_FIND_MAX_BYTES 20");
    for (tool, args) in [("cc", c), ("c++", cpp)] {
        match accepts(tool, &args, &h) {
            None => eprintln!("NOT DONE: {tool} is not installed"),
            Some(ok) => {
                assert!(ok, "{tool} must accept the header");
                assert_eq!(
                    accepts(tool, &args, &small),
                    Some(false),
                    "{tool}: the size check must fire"
                );
            }
        }
    }
}

#[test]
fn the_swift_file_compiles_when_swiftc_exists() {
    let s = files_of("testdata/find/firmware.yaml").expect("generates")["blink.find.swift"].clone();
    match accepts("swiftc", &["-typecheck", "-"], &s) {
        None => eprintln!("NOT DONE: swiftc is not installed"),
        Some(ok) => assert!(ok, "swiftc must accept the file"),
    }
}

/// The example project's generated files must be the ones on disk; FIND_UPDATE=1 rewrites them.
#[test]
fn the_example_output_is_current() {
    let dir = std::path::PathBuf::from(here("../examples/find"));
    let map = BTreeMap::from([(
        "wiring".to_owned(),
        dir.join("firmware.yaml").display().to_string(),
    )]);
    crate::setup();
    for (name, text) in render_all(&map, None).expect("generates") {
        let path = dir.join(&name);
        if std::env::var("FIND_UPDATE").is_ok() {
            std::fs::create_dir_all(path.parent().expect("has a folder"))
                .expect("makes the folder");
            std::fs::write(&path, &text).expect("writes");
        }
        assert_eq!(
            std::fs::read_to_string(&path).unwrap_or_default(),
            text,
            "{name} is out of date: run FIND_UPDATE=1 cargo test"
        );
    }
}
