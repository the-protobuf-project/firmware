//! Tests of `fw watch` with a fake Python: it logs `idf.py monitor`, opens no port.

use crate::call::Say;
use crate::fakes::Fx;
use crate::fsx::R;
use crate::testutil::put;
use crate::watch::watch;

/// Runs `fw watch` with these options in the world of `fx`.
fn run(fx: &Fx, more: &[&str]) -> (R<i32>, Say) {
    let mut say = Say::new(false);
    let r = watch(&fx.args("watch", more), None, &fx.env(), &fx.dev, &mut say);
    (r, say)
}

/// Pretends that `fw build` ran.
fn built(fx: &Fx) {
    put(
        &fx.project.join("build/esp32s3-esp-idf/fw-build.json"),
        "{}",
    );
}

#[test]
fn dry_run_prints_the_command_and_nothing_else() {
    let fx = Fx::new("w-dry");
    let p = fx.port("cu.usbmodem1", true);
    built(&fx);
    let (r, say) = run(&fx, &["--dry-run"]);
    assert_eq!(r, Ok(0));
    assert!(
        say.text().contains(&format!("-p {p} monitor")),
        "{}",
        say.text()
    );
    assert!(fx.calls().is_empty(), "no program ran: {:?}", fx.calls());
    let none = Fx::new("w-dry-none");
    let (r, say) = run(&none, &["--dry-run"]);
    assert_eq!(r, Ok(0));
    assert!(
        say.text().contains("-p PORT monitor") && say.text().contains("no build to watch"),
        "{}",
        say.text()
    );
}

#[test]
fn the_real_run_calls_idf_py_monitor_on_the_one_port() {
    let fx = Fx::new("w-real");
    let p = fx.port("cu.usbmodem1", true);
    built(&fx);
    assert_eq!(run(&fx, &[]).0, Ok(0));
    let calls = fx.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(
        calls[0].starts_with("python ") && calls[0].ends_with(&format!("-p {p} monitor")),
        "{calls:?}"
    );
    assert!(calls[0].contains("tools/idf.py -B"), "{calls:?}");
}

#[test]
fn a_missing_monitor_package_is_one_sentence_that_names_it_and_a_way_out() {
    let fx = Fx::new("w-package");
    fx.port("cu.usbmodem1", true);
    built(&fx);
    fx.say(
        "pyfail",
        "Traceback\nModuleNotFoundError: No module named 'esp_idf_monitor'\n",
    );
    let e = run(&fx, &[]).0.expect_err("no package");
    assert!(
        e.contains("esp-idf-monitor")
            && e.contains("is missing")
            && e.contains("screen PORT 115200"),
        "{e}"
    );
    assert!(!e.contains('\n') && !e.contains("Traceback"), "{e}");
    fx.say("pyfail", "another reason\n");
    let e = run(&fx, &[]).0.expect_err("fails");
    assert!(e.contains("another reason"), "{e}");
}

#[test]
fn two_ports_or_no_build_stop_with_a_message() {
    let fx = Fx::new("w-stop");
    fx.port("cu.usbmodem1", true);
    fx.port("cu.usbmodem2", true);
    built(&fx);
    let e = run(&fx, &[]).0.expect_err("two ports");
    assert!(e.contains("never guesses") && e.contains("--port"), "{e}");
    let p = fx.port("ttyACM0", true);
    let nobuild = Fx::new("w-nobuild");
    let q = nobuild.port("cu.usbmodem1", true);
    let e = run(&nobuild, &["--port", &q]).0.expect_err("no build");
    assert!(e.contains("fw build"), "{e}");
    assert!(nobuild.calls().is_empty() && !p.is_empty());
}
