//! Tests of `--wiring firmware.NAME.yaml`: its name, its build with fake tools, and its generated files.

use crate::args::{Args, parse};
use crate::build::{Built, make};
use crate::call::Say;
use crate::fakes::Fx;
use crate::find::{Where, find};
use crate::flash_fx::flash;
use crate::fsx::{R, files};
use crate::generate::{NEEDS, run};
use crate::testutil::{put, strings};
use crate::variant::Variant;
use std::fs;
use std::path::Path;

/// The flag of the second firmware file of these tests.
const RADIO: [&str; 2] = ["--wiring", "firmware.radio.yaml"];

/// The variant of a command line.
fn of(file: &str) -> R<Variant> {
    Variant::of(&parse(&strings(&["build", "--wiring", file])).expect("parses"))
}

/// A world whose project has a second firmware file: blink over Bluetooth.
fn world(name: &str) -> Fx {
    let fx = Fx::new(name);
    let y = fs::read_to_string(fx.project.join("firmware.yaml")).expect("read");
    put(
        &fx.project.join("firmware.radio.yaml"),
        &y.replace("transports: [serial]", "transports: [bluetooth]"),
    );
    fx
}

#[test]
fn the_file_is_a_name_in_the_project_and_never_a_path() {
    let v = of("firmware.radio-2.yaml").expect("a name");
    assert_eq!(v.build("esp32s3", "esp-idf"), "esp32s3-esp-idf-radio-2");
    assert_eq!(v.own_gen().as_deref(), Some("gen-radio-2"));
    let main = of("firmware.yaml").expect("the main one");
    assert_eq!(main.build("b", "f"), "b-f");
    assert_eq!((main.own_gen(), main.flag()), (None, String::new()));
    for bad in [
        "other.yaml",
        "firmware..yaml",
        "firmware.a/b.yaml",
        "firmware.../x.yaml",
        "firmware.A.yaml",
        "firmware.-a.yaml",
        "firmware.a.yml",
        "/firmware.a.yaml",
        "",
    ] {
        let e = of(bad).expect_err(bad);
        assert!(e.contains("firmware.NAME.yaml"), "{bad}: {e}");
    }
}

#[test]
fn it_builds_in_a_folder_of_its_own_with_its_own_settings() {
    let fx = world("v-build");
    put(&fx.project.join("esp-idf/sdkconfig.radio"), "# fake\n");
    put(&fx.project.join("esp-idf/sdkconfig.release"), "# fake\n");
    let mut say = Say::new(false);
    let a = fx.args("build", &[RADIO[0], RADIO[1], "--release"]);
    let r = make(&a, None, &fx.env(), &|_| Ok(0), true, &mut say);
    let Ok(Built::Done(info)) = r else {
        panic!("{}", say.text())
    };
    let out = fx.project.join("build/esp32s3-esp-idf-radio");
    assert_eq!(info.out, out);
    let calls = fx.calls();
    let e = fx.project.join("esp-idf").display().to_string();
    let list = format!(
        "-DSDKCONFIG_DEFAULTS={e}/sdkconfig.defaults;{e}/sdkconfig.radio;{e}/sdkconfig.release"
    );
    assert!(calls[0].contains(&list), "{}", calls[0]);
    assert!(calls[0].contains("-DTPP_FW_GEN=gen-radio"), "{}", calls[0]);
    assert!(!fx.project.join("build/esp32s3-esp-idf").exists());
    let a = fx.args("build", &[]);
    assert!(make(&a, None, &fx.env(), &|_| Ok(0), true, &mut say).is_ok());
    let last = fx.calls()[calls.len()].clone();
    assert!(
        !last.contains("TPP_FW_GEN") && !last.contains("sdkconfig.radio"),
        "the first firmware file knows nothing of the second: {last}"
    );
}

#[test]
fn a_name_of_two_words_takes_the_settings_of_the_first_too() {
    let fx = world("v-words");
    let entry = fx.project.join("esp-idf");
    for f in ["radio", "radio-safe", "safe"] {
        put(&entry.join(format!("sdkconfig.{f}")), "# fake\n");
    }
    let want = |file: &str, names: &[&str]| {
        let list = of(file).expect("a name").defaults(&entry, false);
        let all: Vec<_> = names.iter().map(|n| entry.join(n)).collect();
        assert_eq!(list, all, "{file}");
    };
    let (all, one) = ("sdkconfig.defaults", "sdkconfig.radio");
    let two = "sdkconfig.radio-safe";
    want("firmware.radio-safe.yaml", &[all, one, two]);
    want("firmware.radio-other.yaml", &[all, one]);
    want("firmware.yaml", &[all]);
}

#[test]
fn stale_files_and_another_framework_stop_it() {
    let fx = world("v-stop");
    let mut say = Say::new(false);
    let a = fx.args("build", &RADIO);
    let r = make(&a, None, &fx.env(), &|_| Ok(1), true, &mut say);
    assert!(matches!(r, Ok(Built::Stop(1))));
    assert!(
        say.text().contains("--wiring firmware.radio.yaml`"),
        "{}",
        say.text()
    );
    let y = fs::read_to_string(fx.project.join("firmware.yaml")).expect("read");
    put(
        &fx.project.join("firmware.radio.yaml"),
        &y.replace("framework: esp-idf", "framework: arduino"),
    );
    let r = make(&a, None, &fx.env(), &|_| Ok(0), true, &mut say);
    let Err(e) = r else { panic!("must fail") };
    assert!(e.contains("works with esp-idf only"), "{e}");
    assert!(fx.calls().is_empty());
}

#[test]
fn the_plan_of_flash_names_the_second_file_everywhere() {
    let fx = world("v-dry");
    fx.port("cu.usbmodem1", true);
    let (r, say) = flash(&fx, &["--dry-run", RADIO[0], RADIO[1]], None);
    let said = say.text();
    assert_eq!(r, Ok(0), "{said}");
    for want in [
        "fw generate --check --project",
        " --wiring firmware.radio.yaml\n",
        "build/esp32s3-esp-idf-radio",
        "--wiring firmware.radio.yaml --port",
        "-DTPP_FW_GEN=gen-radio",
    ] {
        assert!(said.contains(want), "{want} is not in {said}");
    }
}

/// Runs `fw generate` with the real tools of the environment, or says None when they are not there.
fn generate(fx: &Fx, more: &[&str]) -> Option<R<i32>> {
    let env = |n: &str| match n {
        "TPP_SCRATCH" => Some(fx.root.0.join("scratch").display().to_string()),
        _ => std::env::var(n).ok(),
    };
    let mut line = vec!["generate", "--project"];
    let p = fx.project.display().to_string();
    line.push(&p);
    line.extend(more);
    let a: Args = parse(&strings(&line)).expect("parses");
    let w = Where {
        project: Path::new(&p),
        exe_dir: None,
        env: &env,
    };
    if let Err(e) = find(NEEDS, &a.flags, &w) {
        eprintln!("not run: {e}");
        return None;
    }
    Some(run(&a, None, &env))
}

#[test]
fn its_generated_files_have_a_folder_and_the_rest_is_shared() {
    let fx = world("v-gen");
    let Some(first) = generate(&fx, &[]) else {
        return;
    };
    assert_eq!(first, Ok(0));
    let gen_text = |f: &str| fs::read_to_string(fx.project.join(f)).expect(f);
    let before = files(&fx.project.join("gen")).expect("listed");
    let check = [RADIO[0], RADIO[1], "--check"];
    assert_eq!(generate(&fx, &check), Some(Ok(1)), "not made yet");
    assert_eq!(generate(&fx, &RADIO), Some(Ok(0)));
    assert_eq!(generate(&fx, &check), Some(Ok(0)));
    assert_eq!(
        generate(&fx, &["--check"]),
        Some(Ok(0)),
        "gen/ is as it was"
    );
    assert_eq!(files(&fx.project.join("gen")).expect("listed"), before);
    let own = files(&fx.project.join("gen-radio")).expect("listed");
    assert!(own.iter().all(|f| f.starts_with("firmware")), "{own:?}");
    assert!(gen_text("gen-radio/firmware/blink.app_main.cpp").contains("bluetooth::Connect("));
    assert!(gen_text("gen/firmware/blink.app_main.cpp").contains("serial::Connect("));
    let lock = [RADIO[0], RADIO[1], "--update-lock"];
    assert!(generate(&fx, &lock).expect("tools").is_err());
    put(&fx.project.join("gen/link/link.link.json"), "{}");
    assert_eq!(generate(&fx, &check), Some(Ok(1)), "gen/ is stale");
    assert_eq!(generate(&fx, &RADIO), Some(Ok(1)), "and nothing is written");
}
