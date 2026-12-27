//! Tests of `fw build` with fake cmake, ninja and size programs.

use crate::build::{Built, make};
use crate::call::Say;
use crate::fakes::Fx;
use crate::fsx::R;
use crate::testutil::put;
use std::fs;

/// Builds with a gate that says `code` (0: gen/ is current).
fn build(fx: &Fx, more: &[&str], code: i32, image: bool) -> (R<Built>, Say) {
    let mut say = Say::new(false);
    let a = fx.args("build", more);
    let r = make(&a, None, &fx.env(), &|_| Ok(code), image, &mut say);
    (r, say)
}

/// The info of a finished build.
fn done(r: R<Built>) -> crate::buildinfo::BuildInfo {
    match r.expect("built") {
        Built::Done(i) => i,
        Built::Stop(c) => panic!("stopped with {c}"),
    }
}

#[test]
fn esp_idf_build_makes_the_calls_of_the_recipe_offline() {
    let fx = Fx::new("b-recipe");
    let (r, say) = build(&fx, &[], 0, false);
    let info = done(r);
    let calls = fx.calls();
    assert_eq!(calls.len(), 3, "{calls:?}");
    let out = fx.project.join("build/esp32s3-esp-idf");
    let (cfg, bld) = (&calls[0], &calls[1]);
    for want in [
        "-G Ninja".to_owned(),
        "-DIDF_TARGET=esp32s3".to_owned(),
        "-DPYTHON_DEPS_CHECKED=1".to_owned(),
        format!("-DTPP_NANOPB_DIR={}/nanopb", fx.root.0.display()),
        format!("-B {}", out.display()),
        format!("-DSDKCONFIG={}/sdkconfig", out.display()),
        format!(
            "-DSDKCONFIG_DEFAULTS={}/esp-idf/sdkconfig.defaults",
            fx.project.display()
        ),
        "PIP_NO_INDEX=1".to_owned(),
        "IDF_COMPONENT_MANAGER=0".to_owned(),
        "PLATFORMIO_OFFLINE=1".to_owned(),
    ] {
        assert!(cfg.contains(&want), "{want} in {cfg}");
    }
    assert!(
        cfg.contains("IDF_PATH=") && !cfg.contains("IDF_PATH= "),
        "{cfg}"
    );
    assert!(
        bld.contains(&format!("--build {} --target blink.elf", out.display())),
        "{bld}"
    );
    assert!(
        calls[2].starts_with("size ") && calls[2].ends_with("blink.elf"),
        "{calls:?}"
    );
    assert!(
        say.text().contains("1000"),
        "the sizes are printed: {}",
        say.text()
    );
    assert_eq!(
        (info.chip.as_str(), info.flash_size, info.image),
        ("esp32s3", 8 << 20, false)
    );
    let json = fs::read_to_string(out.join("fw-build.json")).expect("fw-build.json");
    assert!(
        json.contains("\"chip\": \"esp32s3\"") && json.contains("8388608"),
        "{json}"
    );
}

#[test]
fn the_image_asks_for_the_all_target_and_release_adds_its_defaults() {
    let fx = Fx::new("b-image");
    put(&fx.project.join("esp-idf/sdkconfig.release"), "# fake\n");
    let (r, _) = build(&fx, &["--release"], 0, true);
    let info = done(r);
    assert!(info.image && info.release);
    let calls = fx.calls();
    assert!(calls[1].contains("--target all"), "{calls:?}");
    assert!(
        calls[0].contains("sdkconfig.defaults;") && calls[0].contains("sdkconfig.release"),
        "{calls:?}"
    );
}

#[test]
fn stale_generated_files_stop_the_build_before_any_vendor_call() {
    let fx = Fx::new("b-stale");
    let (r, say) = build(&fx, &[], 1, false);
    assert!(matches!(r, Ok(Built::Stop(1))));
    assert!(
        say.text().contains("Run `fw generate --project"),
        "{}",
        say.text()
    );
    assert!(fx.calls().is_empty(), "no vendor program ran");
}

#[test]
fn a_refused_firmware_yaml_stops_the_build() {
    let fx = Fx::new("b-refused");
    let y = fs::read_to_string(fx.project.join("firmware.yaml")).expect("read");
    put(
        &fx.project.join("firmware.yaml"),
        &y.replace("pin: 2", "pin: unknown"),
    );
    let (r, say) = build(&fx, &[], 0, false);
    assert!(matches!(r, Ok(Built::Stop(1))));
    assert!(say.text().contains("wiring.led.pin"), "{}", say.text());
    assert!(fx.calls().is_empty());
}

#[test]
fn a_missing_tool_is_one_clear_message() {
    let fx = Fx::new("b-missing");
    let env = |n: &str| (n != "TPP_CMAKE").then(|| fx.env()(n)).flatten();
    let a = fx.args("build", &[]);
    let r = make(&a, None, &env, &|_| Ok(0), false, &mut Say::new(false));
    let Err(e) = r else { panic!("must fail") };
    assert!(
        e.contains("cmake is missing") && e.contains("TPP_CMAKE") && e.contains("--cmake"),
        "{e}"
    );
    assert_eq!(e.lines().count(), 1, "{e}");
    assert!(fx.calls().is_empty());
}

#[test]
fn the_build_name_must_be_the_one_of_firmware_yaml_and_the_entry_must_exist() {
    let fx = Fx::new("b-name");
    let (r, _) = build(&fx, &["--build", "pico2w-pico"], 0, false);
    let Err(e) = r else { panic!("must fail") };
    assert!(
        e.contains("esp32s3-esp-idf") && e.contains("pico2w-pico"),
        "{e}"
    );
    let (r, _) = build(&fx, &["--build", "esp32s3-esp-idf"], 0, false);
    assert!(r.is_ok());
    fs::remove_dir_all(fx.project.join("esp-idf")).expect("remove the entry");
    let Err(e) = build(&fx, &[], 0, false).0 else {
        panic!("must fail")
    };
    assert!(
        e.contains("no ESP-IDF entry") && e.contains("esp-idf/CMakeLists.txt"),
        "{e}"
    );
}

#[test]
fn the_host_build_is_plain_cmake() {
    let fx = Fx::new("b-host");
    let y = fs::read_to_string(fx.project.join("firmware.yaml")).expect("read");
    let y = y
        .replace("board: esp32s3", "board: host")
        .replace("framework: esp-idf", "framework: host");
    put(&fx.project.join("firmware.yaml"), &y);
    put(&fx.project.join("host/CMakeLists.txt"), "# fake\n");
    let info = done(build(&fx, &[], 0, false).0);
    let calls = fx.calls();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        calls[0].contains("-S") && calls[0].contains("-DCMAKE_BUILD_TYPE=Debug"),
        "{calls:?}"
    );
    assert!(
        calls[1].contains("--build") && !calls[1].contains("--target"),
        "{calls:?}"
    );
    assert_eq!(info.chip, "host");
}
