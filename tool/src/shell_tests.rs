//! Tests of build and test in a project with config/, with the fake programs of fakes.rs.

use crate::build::{Built, make};
use crate::call::Say;
use crate::fakes::Fx;
use crate::flash_fx::flash;
use crate::test_run::test;
use crate::testutil::put;
use std::fs;

/// The fake project with config/ and without a folder esp-idf/; enabled is the value of config/bluetooth.ini.
fn world(name: &str, enabled: &str) -> Fx {
    let fx = Fx::new(name);
    let p = &fx.project;
    fs::remove_dir_all(p.join("esp-idf")).expect("removed");
    let yaml = fs::read_to_string(p.join("firmware.yaml")).expect("read");
    let kept: Vec<_> = yaml
        .lines()
        .filter(|l| !l.contains("transports:"))
        .collect();
    put(&p.join("firmware.yaml"), &(kept.join("\n") + "\n"));
    put(&p.join("CMakeLists.txt"), "# fake\n");
    put(&p.join("config/usb.ini"), "[usb]\nport = usb\n");
    let bluetooth = format!("[bluetooth]\nenabled = {enabled}\nstart_with = usb\n");
    put(&p.join("config/bluetooth.ini"), &bluetooth);
    put(
        &p.join("config/device.ini"),
        "[device]\nname = My Lamp\nversion = 1.2.0\nconsole = uart0\nmain_stack = 8192\noptimize = size\nflash = 8MB\n",
    );
    fx
}

#[test]
fn a_build_takes_the_project_itself_and_every_key_of_config() {
    let fx = world("s-build", "switchable");
    let a = fx.args("build", &[]);
    let mut say = Say::new(false);
    let made = make(&a, None, &fx.env(), &|_| Ok(0), false, &mut say).expect("built");
    assert!(matches!(made, Built::Done(_)));
    let calls = fx.calls();
    for want in [
        format!("-S {} ", fx.project.display()),
        "-DTPP_CFG_BLUETOOTH_ENABLED=switchable".to_owned(),
        "-DTPP_CFG_USB_PORT=usb".to_owned(),
        "-DTPP_CFG_DEVICE_NAME=My Lamp".to_owned(),
        "-DTPP_CFG_DEVICE_FLASH=8MB".to_owned(),
    ] {
        assert!(calls[0].contains(&want), "{want} in {}", calls[0]);
    }
}

#[test]
fn a_wrong_value_stops_the_build_before_any_call() {
    let fx = world("s-wrong", "perhaps");
    let a = fx.args("build", &[]);
    let r = make(&a, None, &fx.env(), &|_| Ok(0), false, &mut Say::new(false));
    assert!(matches!(r, Ok(Built::Stop(1))));
    assert!(fx.calls().is_empty());
}

#[test]
fn fw_test_builds_host_and_runs_the_tests() {
    let fx = world("s-test", "no");
    let runtime = fx.root.0.join("runtime");
    fs::create_dir_all(&runtime).expect("made");
    let r = runtime.display().to_string();
    let a = fx.args("test", &["--runtime", &r]);
    assert_eq!(
        test(&a, None, &fx.env(), &|_| Ok(0), &mut Say::new(false)),
        Ok(0)
    );
    let (calls, out) = (fx.calls(), fx.project.join("build/host"));
    assert_eq!(calls.len(), 3, "{calls:?}");
    assert!(calls[0].contains(&format!(
        "-S {}/host -B {}",
        fx.project.display(),
        out.display()
    )));
    assert!(calls[0].contains(&format!("-DTPP_RUNTIME_CPP={r}")));
    assert!(calls[2].contains(&format!("--build {} --target test", out.display())));
}

#[test]
fn fw_test_stops_for_stale_files_a_missing_runtime_and_a_project_without_config() {
    let fx = world("s-stop", "no");
    let a = fx.args("test", &[]);
    let run = |code: i32| test(&a, None, &fx.env(), &|_| Ok(code), &mut Say::new(false));
    assert_eq!(run(1), Ok(1));
    assert!(run(0).expect_err("no runtime").contains("TPP_RUNTIME"));
    fs::remove_dir_all(fx.project.join("config")).expect("removed");
    assert!(run(0).expect_err("no config").contains("config/"));
    assert!(fx.calls().is_empty());
}

#[test]
fn a_flash_builds_from_the_project_itself_and_writes_after_a_yes() {
    let fx = world("s-flash", "no");
    let _port = fx.port("cu.usbmodem1", true);
    let (r, say) = flash(&fx, &["--yes"], None);
    assert_eq!(r, Ok(0), "{}", say.text());
    let calls = fx.calls();
    let configure = calls.iter().find(|c| c.starts_with("cmake -G"));
    let configure = configure.expect("configured");
    assert!(configure.contains(&format!("-S {} ", fx.project.display())));
    assert!(configure.contains("-DTPP_CFG_USB_PORT=usb"), "{configure}");
    assert!(calls.iter().any(|c| c.contains("0x10000")), "{calls:?}");
}
