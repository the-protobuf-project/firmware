//! Tests of generate and check on a copy of FW/examples/blink in a temporary
//! folder. The tests that run the generators need the tools (the variables
//! TPP_PROTOC_GEN_LINK, TPP_PROTOC_GEN_FIRMWARE, TPP_NANOPB_DIR, TPP_PYTHON,
//! TPP_INC_GOOGLE, TPP_INC_BUF); without them they print why and pass.

use crate::args::{Args, Cmd, parse};
use crate::find::{Where, find};
use crate::fsx::{copy_tree, diff, files};
use crate::generate::{NEEDS, run};
use crate::testutil::{put, strings, temp};
use std::fs;
use std::path::{Path, PathBuf};

/// Reads the real environment.
fn env(n: &str) -> Option<String> {
    std::env::var(n).ok()
}

/// The blink example of the repository.
fn blink() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/blink")
}

/// Copies blink to a temporary folder, with the pin set when `pin` is given.
fn project(t: &Path, pin: Option<u32>) -> PathBuf {
    let p = t.join("blink");
    copy_tree(&blink(), &p).expect("copied");
    if let Some(n) = pin {
        let y = fs::read_to_string(p.join("firmware.yaml")).expect("read");
        put(
            &p.join("firmware.yaml"),
            &y.replace("pin: unknown", &format!("pin: {n}")),
        );
    }
    p
}

/// The arguments: the command and the project.
fn args(cmd: &str, p: &Path, more: &[&str]) -> Args {
    let mut v = strings(&[cmd, "--project", p.to_str().expect("utf8")]);
    v.extend(strings(more));
    parse(&v).expect("parses")
}

/// True when the generators can run here; otherwise prints why.
fn have_tools() -> bool {
    let w = Where {
        project: &blink(),
        exe_dir: None,
        env: &env,
    };
    match find(NEEDS, &Default::default(), &w) {
        Ok(_) => true,
        Err(e) => {
            println!("SKIPPED: the generators are not all found here:\n{e}");
            false
        }
    }
}

#[test]
fn check_refuses_the_real_blink_and_accepts_pin_2() {
    let t = temp("check");
    let real = args("check", &blink(), &[]);
    assert_eq!(real.cmd, Cmd::Check);
    assert_eq!(crate::check::run(&real, None, &|_| None), Ok(1));
    let copy = project(&t.0, Some(2));
    assert_eq!(
        crate::check::run(&args("check", &copy, &[]), None, &|_| None),
        Ok(0)
    );
    let two = fs::read_to_string(copy.join("firmware.yaml"))
        .expect("read")
        .replace("[serial]", "[memory]");
    put(&copy.join("firmware.yaml"), &two);
    assert_eq!(
        crate::check::run(&args("check", &copy, &["--release"]), None, &|_| None),
        Ok(1)
    );
}

#[test]
fn generate_matches_the_committed_gen_and_check_sees_staleness() {
    if !have_tools() {
        return;
    }
    let t = temp("generate");
    let p = project(&t.0, None);
    // The committed gen/ is made from this wiring file, not from firmware.yaml, whose pin is not known.
    fs::copy(p.join("firmware.test-pin.yaml"), p.join("firmware.yaml")).expect("wiring");
    fs::remove_dir_all(p.join("gen")).expect("remove the copy's gen");
    let scratch = t.0.join("scratch");
    let scratch = scratch.to_str().expect("utf8").to_owned();
    let env = move |n: &str| {
        if n == "TPP_SCRATCH" {
            Some(scratch.clone())
        } else {
            env(n)
        }
    };
    assert_eq!(run(&args("generate", &p, &[]), None, &env), Ok(0));
    let stale = diff(&p.join("gen"), &blink().join("gen"), "gen/").expect("compared");
    assert!(stale.is_empty(), "{stale:?}");
    assert!(
        files(&p.join("gen"))
            .expect("listed")
            .iter()
            .any(|f| f.ends_with("blink.wiring.hpp"))
    );
    assert_eq!(run(&args("generate", &p, &["--check"]), None, &env), Ok(0));
    fs::write(p.join("gen/link/link.link.json"), "{}").expect("break a file");
    assert_eq!(run(&args("generate", &p, &["--check"]), None, &env), Ok(1));
    assert_eq!(run(&args("generate", &p, &[]), None, &env), Ok(0));
    assert_eq!(
        run(&args("generate", &p, &["--check"]), None, &env),
        Ok(0),
        "a second run gives the same bytes"
    );
    let lock = fs::read_to_string(p.join("link.lock"))
        .expect("read")
        .replace("id: 34", "id: 36");
    put(&p.join("link.lock"), &lock);
    assert_eq!(
        run(&args("generate", &p, &["--check"]), None, &env),
        Ok(1),
        "a stale lock"
    );
}

#[test]
fn generate_refuses_pin_unknown_and_writes_nothing() {
    if !have_tools() {
        return;
    }
    let t = temp("refuse");
    let p = project(&t.0, None);
    fs::remove_dir_all(p.join("gen")).expect("remove the copy's gen");
    assert_eq!(run(&args("generate", &p, &[]), None, &env), Ok(1));
    assert!(!p.join("gen").exists(), "nothing was written");
}
