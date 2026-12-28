//! Tests of the names that Arduino takes: of a project, a part and a proto package.

use crate::emit_run::render_all;
use crate::emit_tests::file;
use crate::read::read;
use std::collections::BTreeMap;

/// firmware.yaml of a project with this name, part and framework.
fn yaml(name: &str, part: &str, framework: &str) -> String {
    format!(
        "firmware: v1\nname: {name}\nproto: p.proto\nbuild:\n  board: esp32s3\n  framework: {framework}\n  transports: [serial]\nwiring:\n  {part}:\n    part: output\n    pin: 2\n    safe: \"off\"\n"
    )
}

/// Generates a project whose proto has this package; the error, if any.
fn generated(tag: &str, package: &str, framework: &str) -> Result<(), String> {
    let t = std::env::temp_dir().join(format!("fw-names-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&t).expect("folder");
    let put = |n: &str, text: &str| {
        std::fs::write(t.join(n), text).expect("write");
        t.join(n).display().to_string()
    };
    let map = BTreeMap::from([
        (
            "wiring".to_owned(),
            put("f.yaml", &yaml("lamp", "led", framework)),
        ),
        (
            "contract".to_owned(),
            put("c.json", "{\"max_message\": 244}"),
        ),
    ]);
    let mut f = file();
    f.package = package.into();
    f.services[0].methods.clear(); // they have no messages here
    let out = render_all(&map, Some(&f));
    std::fs::remove_dir_all(&t).expect("cleaned");
    out.map(|_| ())
}

#[test]
fn a_package_that_would_be_a_taken_namespace_is_refused_for_arduino_only() {
    for (i, (package, word)) in [
        ("delay.v1", "delay"),
        ("system.v1", "system"),
        ("sync", "sync"),
        ("home.PI.v1", "PI"),
        ("home.errno.v1", "errno"),
    ]
    .into_iter()
    .enumerate()
    {
        let e = generated(&format!("a{i}"), package, "arduino").expect_err(package);
        assert!(
            e.starts_with(&format!("x/v1/x.proto: the package `{package}`"))
                && e.contains(&format!("`{word}` would be a C++ namespace")),
            "{e}"
        );
        assert_eq!(generated(&format!("i{i}"), package, "esp-idf"), Ok(()));
    }
    for (i, fine) in ["lamp.v1", "home.delay.v1", "my_delay.v1"]
        .iter()
        .enumerate()
    {
        assert_eq!(
            generated(&format!("f{i}"), fine, "arduino"),
            Ok(()),
            "{fine}"
        );
    }
}

#[test]
fn a_project_cannot_have_the_name_of_a_function_or_type() {
    for name in [
        "system", "sync", "time", "index", "log", "delay", "map", "cache",
    ] {
        let e = read("f.yaml", &yaml(name, "led", "arduino")).expect_err(name);
        assert!(e.to_string().contains("Arduino uses"), "{name}: {e}");
        assert!(
            read("f.yaml", &yaml(name, "led", "esp-idf")).is_ok(),
            "{name}"
        );
    }
    for name in ["blink", "bench", "dial", "parking", "lamp", "thermostat"] {
        assert!(
            read("f.yaml", &yaml(name, "led", "arduino")).is_ok(),
            "{name}"
        );
    }
}

#[test]
fn a_part_cannot_have_the_name_of_a_macro() {
    for part in ["errno", "LED_BUILTIN", "stdin"] {
        let e = read("f.yaml", &yaml("lamp", part, "arduino")).expect_err(part);
        assert!(e.to_string().contains(&format!("wiring.{part}")), "{e}");
    }
    assert!(
        read("f.yaml", &yaml("lamp", "alarm", "arduino")).is_ok(),
        "a member of a struct"
    );
}

#[test]
fn the_measured_list_is_whole() {
    let all: Vec<&str> = include_str!("arduino_names.txt")
        .split_whitespace()
        .collect();
    assert!(all.windows(2).all(|w| w[0] < w[1]), "sorted, each once");
    assert!(all.len() > 2000 && all.contains(&"abort") && all.contains(&"yield"));
}
