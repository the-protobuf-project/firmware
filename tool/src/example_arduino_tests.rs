//! Tests of examples/blink-arduino: it is examples/blink with one other line in
//! firmware.yaml. The owner's file is the same, and the generated files differ in the entry only.

use crate::args::parse;
use crate::find::{Where, find};
use crate::fsx::{copy_tree, diff};
use crate::generate::{NEEDS, run};
use crate::testutil::{strings, temp};
use std::fs;
use std::path::{Path, PathBuf};

/// A folder of examples/.
fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples")
        .join(name)
}

#[test]
fn the_owner_writes_the_same_for_both_frameworks() {
    let (a, b) = (example("blink-arduino"), example("blink"));
    for f in [
        "app/app.hpp",
        "proto/blink/v1/blink.proto",
        "link.yaml",
        "link.lock",
    ] {
        let read = |p: PathBuf| fs::read(p.join(f)).expect(f);
        assert!(read(a.clone()) == read(b.clone()), "{f} differs");
    }
    let lines = diff(&a.join("gen"), &b.join("gen"), "").expect("compared");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[0].starts_with("firmware/blink.app_main.cpp: extra"),
        "{lines:?}"
    );
    assert!(
        lines[1].starts_with("firmware/blink.ino: missing"),
        "{lines:?}"
    );
    let code = |f: &str| -> Vec<String> {
        let t = fs::read_to_string(f).expect("read");
        t.lines()
            .map(|l| l.split('#').next().unwrap_or("").trim_end().to_owned())
            .filter(|l| !l.is_empty())
            .collect()
    };
    for y in ["firmware.yaml", "firmware.test-pin.yaml"] {
        let of = |p: &Path| code(p.join(y).to_str().expect("utf8"));
        let changed: Vec<(String, String)> = of(&a)
            .into_iter()
            .zip(of(&b))
            .filter(|(x, y)| x != y)
            .collect();
        assert_eq!(
            changed,
            [(
                "  framework: arduino".to_owned(),
                "  framework: esp-idf".to_owned()
            )],
            "{y}"
        );
    }
}

#[test]
fn the_committed_gen_is_what_the_generators_make() {
    let real = |n: &str| std::env::var(n).ok();
    let from = example("blink-arduino");
    let w = Where {
        project: &from,
        exe_dir: None,
        env: &real,
    };
    if let Err(e) = find(NEEDS, &Default::default(), &w) {
        println!("SKIPPED: the generators are not all found here:\n{e}");
        return;
    }
    let t = temp("blink-arduino");
    let p = t.0.join("p");
    copy_tree(&from, &p).expect("copied");
    fs::copy(p.join("firmware.test-pin.yaml"), p.join("firmware.yaml")).expect("the test pin");
    let scratch = t.0.join("scratch").display().to_string();
    let env = |n: &str| {
        if n == "TPP_SCRATCH" {
            Some(scratch.clone())
        } else {
            real(n)
        }
    };
    let v = strings(&[
        "generate",
        "--check",
        "--project",
        p.to_str().expect("utf8"),
    ]);
    assert_eq!(run(&parse(&v).expect("parses"), None, &env), Ok(0));
}
