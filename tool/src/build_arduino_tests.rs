//! Tests of the call of arduino-cli: its arguments for an unpacked core and for
//! a usual install, its variables, and what fw says when something is missing.

use crate::fakes_arduino::Ax;
use crate::testutil::put;
use std::fs;

/// The last call of arduino-cli, and the line with its variables.
fn last(ax: &Ax) -> (String, String) {
    let mut c = ax.fx.calls();
    let env = c.pop().expect("the variables");
    (c.pop().expect("the call"), env)
}

#[test]
fn an_unpacked_core_is_reached_by_a_link_and_overrides() {
    let ax = Ax::new("ab-core");
    let said = ax.built();
    let (call, env) = last(&ax);
    let out = ax.out("");
    let (root, o) = (ax.at("").display().to_string(), out.display().to_string());
    assert_eq!(
        call,
        format!(
            "arduino-cli compile --no-color --config-file {o}arduino-cli.yaml --fqbn espressif:esp32:esp32s3 --board-options USBMode=hwcdc,CDCOnBoot=cdc --build-property runtime.tools.esp32s3-libs.path={root}libs --build-property runtime.tools.esp-x32.path={root}gcc --build-property runtime.tools.esptool_py.path={root}bin --build-path {o}out {o}blink"
        )
    );
    assert_eq!(
        fs::read_link(ax.out("hardware/espressif/esp32")).expect("a link"),
        ax.at("core")
    );
    let o = o.trim_end_matches('/');
    assert_eq!(
        env,
        format!("env proxy=http://127.0.0.1:9 user={o} data={root}data cache={o}/cache")
    );
    let y = fs::read_to_string(ax.out("arduino-cli.yaml")).expect("read");
    assert!(
        y.contains(&format!(
            "directories:\n  data: \"{root}data\"\n  user: \"{o}\"\n"
        )),
        "{y}"
    );
    assert!(y.contains("metrics:\n  enabled: false\n"), "{y}");
    assert!(
        said.contains("Sketch uses 1000 bytes") && said.contains("Global variables use 200"),
        "{said}"
    );
    assert!(
        !said.contains("Used library") && !said.contains("note:"),
        "{said}"
    );
    let json = fs::read_to_string(ax.out("fw-build.json")).expect("read");
    for want in [
        "\"framework\": \"arduino\"",
        "\"chip\": \"esp32s3\"",
        "8388608",
        "\"image\": true",
    ] {
        assert!(json.contains(want), "{want} in {json}");
    }
}

#[test]
fn a_usual_install_needs_no_override_and_no_link() {
    let mut ax = Ax::new("ab-usual");
    ax.built();
    for k in [
        "TPP_ARDUINO_CORE",
        "TPP_ARDUINO_CORE_LIBS",
        "TPP_ARDUINO_COMPILER",
        "TPP_ARDUINO_ESPTOOL",
        "TPP_ARDUINO_DATA",
    ] {
        ax.vars.remove(k);
    }
    ax.vars.insert("HOME", ax.at("home").display().to_string());
    let core = "home/Library/Arduino15/packages/esp32/hardware/esp32/4.0.1/platform.txt";
    put(&ax.at("home/Library/Arduino15/x"), "");
    let e = ax.refused(&[]);
    assert!(
        e.contains("Boards Manager") && e.contains("fw does not install it"),
        "{e}"
    );
    put(&ax.at(core), "version=4.0.1\n");
    let said = ax.built();
    let (call, env) = last(&ax);
    assert!(
        call.contains("--fqbn esp32:esp32:esp32s3 ") && !call.contains("--build-property"),
        "{call}"
    );
    assert!(
        env.contains("data=") && env.contains("home/Library/Arduino15 "),
        "{env}"
    );
    assert!(
        !ax.out("hardware/espressif/esp32").is_symlink(),
        "the link of the build before is gone"
    );
    assert!(
        said.contains("version 4.0.1") && said.contains("tried with 4.0.0"),
        "{said}"
    );
}

#[test]
fn new_flags_compile_everything_again_also_after_a_failure() {
    let ax = Ax::new("ab-clean");
    ax.built();
    ax.built();
    assert!(!last(&ax).0.contains("--clean"));
    let m = ax.at("rt/firmware/boards/esp32s3/arduino/libraries.txt");
    let t = fs::read_to_string(&m).expect("read");
    put(&m, &t.replace("-DA=1", "-DA=2"));
    ax.fx.say("clifail", "");
    let (r, _) = ax.build(&[]);
    let e = r.err().expect("fails");
    assert!(
        e.contains("arduino-cli failed") && e.contains("blink.ino:1: error"),
        "{e}"
    );
    fs::remove_file(ax.fx.bin.join("clifail")).expect("remove");
    ax.built();
    assert!(last(&ax).0.contains("--clean"));
    ax.built();
    assert!(!last(&ax).0.contains("--clean"));
}

#[test]
fn board_options_of_the_person_are_added_and_never_replace_ours() {
    let ax = Ax::new("ab-options");
    let (r, _) = ax.build(&[
        "--arduino-options",
        "FlashSize=8M, PartitionScheme=default_8MB",
    ]);
    assert!(r.is_ok());
    let call = last(&ax).0;
    assert!(
        call.contains(
            "--board-options USBMode=hwcdc,CDCOnBoot=cdc,FlashSize=8M,PartitionScheme=default_8MB "
        ),
        "{call}"
    );
    let e = ax.refused(&["--arduino-options", "CDCOnBoot=default"]);
    assert!(e.contains("there already, as `CDCOnBoot=cdc`"), "{e}");
    assert!(
        ax.refused(&["--arduino-options", "FlashSize"])
            .contains("KEY=VALUE")
    );
}

#[test]
fn a_missing_tool_or_manifest_is_one_plain_message() {
    let mut ax = Ax::new("ab-missing");
    ax.vars.remove("TPP_ARDUINO_COMPILER");
    let e = ax.refused(&[]);
    assert!(e.contains("--arduino-compiler must be given too"), "{e}");
    ax.vars.remove("TPP_ARDUINO_CLI");
    let e = ax.refused(&[]);
    assert!(
        e.contains("arduino-cli is missing") && e.contains("TPP_ARDUINO_CLI"),
        "{e}"
    );
    let mut ax = Ax::new("ab-missing2");
    fs::remove_file(ax.at("rt/firmware/boards/esp32s3/arduino/libraries.txt")).expect("remove");
    let e = ax.refused(&[]);
    assert!(e.contains("has no Arduino build for esp32s3"), "{e}");
    ax.vars.remove("TPP_RUNTIME");
    let e = ax.refused(&[]);
    assert!(e.contains("TPP_RUNTIME"), "{e}");
}
