//! Tests of a project with no proto of its own (examples/bench): the committed
//! gen/ is what the generators make. Without the tools they print why and pass.

use crate::args::parse;
use crate::find::{Where, find};
use crate::fsx::{copy_tree, diff};
use crate::generate::{NEEDS, run};
use crate::testutil::{put, strings, temp};
use std::fs;
use std::path::Path;

#[test]
fn bench_needs_only_firmware_yaml_and_config_and_its_gen_is_current() {
    let real = |n: &str| std::env::var(n).ok();
    let bench = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/bench");
    let w = Where {
        project: &bench,
        exe_dir: None,
        env: &real,
    };
    if let Err(e) = find(NEEDS, &Default::default(), &w) {
        println!("SKIPPED: the generators are not all found here:\n{e}");
        return;
    }
    let t = temp("bench");
    let p = t.0.join("bench");
    let yaml = fs::read_to_string(bench.join("firmware.yaml")).expect("read");
    fs::create_dir_all(&p).expect("made");
    put(&p.join("firmware.yaml"), &yaml);
    copy_tree(&bench.join("config"), &p.join("config")).expect("copied");
    let scratch = t.0.join("scratch").display().to_string();
    let env = |n: &str| {
        if n == "TPP_SCRATCH" {
            Some(scratch.clone())
        } else {
            real(n)
        }
    };
    let a = |more: &[&str]| {
        let mut v = strings(&["generate", "--project", p.to_str().expect("utf8")]);
        v.extend(strings(more));
        parse(&v).expect("parses")
    };
    assert_eq!(run(&a(&["--update-lock"]), None, &env), Ok(0));
    assert!(!p.join("link.lock").exists(), "the standard lock is used");
    let stale = diff(&p.join("gen"), &bench.join("gen"), "gen/").expect("compared");
    assert_eq!(stale, Vec::<String>::new());
    assert_eq!(run(&a(&["--check"]), None, &env), Ok(0));

    // Blink with the one line, and its own service beside the standard one.
    let b = t.0.join("blink");
    copy_tree(&bench.join("../blink"), &b).expect("copied");
    let yaml = fs::read_to_string(b.join("firmware.test-pin.yaml")).expect("read");
    put(
        &b.join("firmware.yaml"),
        &format!("device_service: true\n{yaml}"),
    );
    let v = strings(&["generate", "--project", b.to_str().expect("utf8")]);
    assert_eq!(run(&parse(&v).expect("parses"), None, &env), Ok(0));
    let app = fs::read_to_string(b.join("gen/firmware/blink.app.hpp")).expect("read");
    assert!(app.contains("if (st) st = this->device.bind(conn, runner, reach);"));
    assert!(b.join("gen/nanopb/tpp/firmware/v1/device.pb.c").is_file());
}
