//! Tests of the gateway: its files, its place in Cargo.lock, and `fw build --gateway` with a fake cargo.

use crate::args::{Args, parse};
use crate::build_gateway::build;
use crate::call::Say;
use crate::fakes::{Fx, script};
use crate::find::{Where, find};
use crate::gateway_step::{files, lock};
use crate::new::run;
use crate::new_tests::{again, env, have_tools, new};
use crate::specs_gateway::GATEWAY_NEEDS;
use crate::template::MARK;
use crate::testutil::{put, temp};
use std::fs;
use std::path::Path;

#[test]
fn every_file_has_the_mark_and_no_word_is_left() {
    for (path, text) in files("lamp") {
        assert!(text.contains(MARK) || path == "Cargo.lock", "{path}");
        assert!(
            !text.contains("@NAME@") && !text.contains("@UPPER@") && !text.contains("@REV@"),
            "{path}"
        );
        assert!(
            text.lines().count() <= 200 || path == "Cargo.lock",
            "{path}"
        );
    }
}

#[test]
fn the_lock_has_the_gateway_in_its_place_and_the_commit_of_cargo_toml() {
    for name in ["aaa", "lamp", "zzz"] {
        let text = lock(name);
        let names: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("name = "))
            .collect();
        let mut sorted = names.clone();
        sorted.sort_by_key(|n| n.trim_matches('"'));
        assert_eq!(names, sorted, "{name}");
        assert!(names.contains(&format!("\"{name}_gateway\"").as_str()));
    }
    let all = files("lamp");
    let toml = &all
        .iter()
        .find(|(p, _)| *p == "Cargo.toml")
        .expect("Cargo.toml")
        .1;
    let rev = toml
        .split("rev = \"")
        .nth(1)
        .and_then(|t| t.split('"').next())
        .expect("a commit");
    assert_eq!(rev.len(), 40, "a whole commit, never a branch");
    assert!(lock("lamp").contains(&format!("runtime-rs?rev={rev}#{rev}")));
}

#[test]
fn it_listens_on_this_computer_only() {
    let all = files("lamp");
    let local = &all
        .iter()
        .find(|(p, _)| *p == "src/local.toml")
        .expect("local.toml")
        .1;
    let hosts: Vec<&str> = local.lines().filter(|l| l.starts_with("host")).collect();
    assert_eq!(hosts, ["host = \"127.0.0.1\""; 3]);
}

/// The world of the tests with a cargo that makes the program, and a runtime with the library.
fn world(name: &str, gateway: bool) -> (Fx, impl Fn(&str) -> Option<String>) {
    let fx = Fx::new(name);
    let cargo = "#!/bin/sh\necho \"cargo $*\" >> LOG\nwhile [ $# -gt 0 ]; do [ \"$1\" = --target-dir ] && out=$2; shift; done\nmkdir -p \"$out/debug\" && : > \"$out/debug/blink_gateway\"\n";
    script(&fx.bin.join("cargo"), cargo, &fx.log);
    put(
        &fx.root.0.join("rt/firmware/gateway/link-host/Cargo.toml"),
        "",
    );
    put(
        &fx.root
            .0
            .join("rt/link/platforms/boards/esp32s3/board.cmake"),
        "",
    );
    if gateway {
        let y = fs::read_to_string(fx.project.join("firmware.yaml")).expect("read");
        put(&fx.project.join("firmware.yaml"), &(y + "gateway: true\n"));
    }
    let (env, cargo, rt) = (fx.env(), fx.bin.join("cargo"), fx.root.0.join("rt"));
    let more = move |n: &str| match n {
        "TPP_CARGO" => Some(cargo.display().to_string()),
        "TPP_RUNTIME" => Some(rt.display().to_string()),
        _ => env(n),
    };
    (fx, more)
}

/// The command line.
fn args(fx: &Fx) -> Args {
    fx.args("build", &["--gateway"])
}

#[test]
fn build_gateway_links_the_library_and_runs_cargo_locked() {
    let (fx, env) = world("gateway", true);
    let mut say = Say::new(false);
    for _ in 0..2 {
        assert_eq!(build(&args(&fx), None, &env, &|_| Ok(0), &mut say), Ok(0));
    }
    let at = fs::read_link(fx.project.join("build/link-host")).expect("a link");
    assert!(at.ends_with("rt/firmware/gateway/link-host"), "{at:?}");
    let calls = fx.calls();
    assert!(
        calls[0].starts_with("cargo build --locked --manifest-path "),
        "{calls:?}"
    );
    assert!(say.text().contains("blink_gateway"), "{}", say.text());
}

#[test]
fn build_gateway_stops_without_the_switch_and_for_stale_files() {
    let (fx, env) = world("gateway-off", false);
    let mut say = Say::new(false);
    let e = build(&args(&fx), None, &env, &|_| Ok(0), &mut say).expect_err("no switch");
    assert!(e.contains("gateway: true"), "{e}");
    let (fx, env) = world("gateway-stale", true);
    assert_eq!(build(&args(&fx), None, &env, &|_| Ok(1), &mut say), Ok(1));
    assert!(fx.calls().is_empty(), "cargo did not run");
    let word = |w: &str| w.to_owned();
    assert!(parse(&[word("test"), word("--gateway")]).is_err());
}

#[test]
fn a_new_project_can_have_a_gateway_and_an_old_one_gets_it_with_one_line() {
    let t = temp("new-gateway");
    let line = |p: &Path| {
        let yaml = fs::read_to_string(p.join("firmware.yaml")).expect("read");
        let lines: Vec<&str> = yaml
            .lines()
            .filter(|l| l.contains("gateway: true"))
            .collect();
        assert_eq!(lines.len(), 1, "{yaml}");
        lines[0].starts_with("gateway: true ")
    };
    let (off, on) = (t.0.join("off"), t.0.join("on"));
    let _ = run(&new("lamp", &off, &[]), None, &|_| None); // without the tools: the files of the owner only
    let _ = run(&new("lamp", &on, &["--gateway"]), None, &|_| None);
    assert!(!line(&off) && line(&on));
    let place = Where {
        project: Path::new("."),
        exe_dir: None,
        env: &env,
    };
    if !have_tools() || find(GATEWAY_NEEDS, &Default::default(), &place).is_err() {
        println!("SKIPPED: kiln or protoc-gen-service is not found here");
        return;
    }
    assert_eq!(again(&on, &["--update-lock"]), Ok(0));
    for f in [
        "Cargo.lock",
        "src/table.rs",
        "src/service/app/lamp.release.toml",
    ] {
        assert!(on.join("gen/gateway").join(f).is_file(), "{f}");
    }
    assert_eq!(again(&on, &["--check"]), Ok(0));
    assert_eq!(again(&off, &["--update-lock"]), Ok(0));
    assert!(!off.join("gen/gateway").exists());
}
