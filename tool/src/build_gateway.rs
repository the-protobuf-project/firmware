//! `fw build --gateway`: builds gen/gateway with cargo. The Link side of it is a library of runtime-cpp, so build/link-host becomes a link to that folder.

use crate::args::Args;
use crate::build::{Gate, real};
use crate::call::{Call, Say};
use crate::find::{Where, find};
use crate::fsx::{R, io};
use crate::generate;
use protoc_gen_firmware::model::Wiring;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

/// The library in runtime-cpp.
const LIBRARY: &str = "firmware/gateway/link-host";

/// Points build/link-host to the library of this runtime-cpp. Something else with that name is not touched.
fn link(project: &Path, runtime: &Path) -> R<()> {
    let library = runtime.join(LIBRARY);
    if !library.join("Cargo.toml").is_file() {
        return Err(format!(
            "fw: this runtime-cpp has no {LIBRARY}: `{}`. Use a newer one.",
            runtime.display()
        ));
    }
    let library = io("find", &library, library.canonicalize())?;
    let at = project.join("build/link-host");
    if at.is_symlink() {
        io("remove the link", &at, fs::remove_file(&at))?;
    } else if at.exists() {
        return Err(format!(
            "fw: `{}` is not the link that fw makes. Move it away.",
            at.display()
        ));
    }
    io(
        "make the folder",
        &project.join("build"),
        fs::create_dir_all(project.join("build")),
    )?;
    io("make the link", &at, symlink(&library, &at))
}

/// What the owner should hear before the build: the devices that the gateway cannot talk to yet.
fn warn(w: &Wiring, say: &mut Say) {
    let says = |topic: &'static str, no: &str| {
        w.config
            .as_ref()
            .is_some_and(|c| c.get(topic, "enabled") != no)
    };
    if w.encryption.is_some() || says("encryption", "no") {
        say.stop("fw: this device has encryption, which the gateway cannot do yet: it will say so and open no session.");
    }
    if says("bluetooth", "no") {
        say.stop("fw: config/bluetooth.ini is not `enabled = no`. The gateway talks over the USB cable only, so the device must use USB when it runs.");
    }
}

/// Builds the gateway and says where it is. Returns the exit code.
pub fn build(
    a: &Args,
    exe_dir: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
    gate: Gate,
    say: &mut Say,
) -> R<i32> {
    let place = Where {
        project: &a.project,
        exe_dir,
        env,
    };
    let runtime = find(&["runtime"], &a.flags, &place)?;
    let runtime = runtime.get("runtime");
    let wiring =
        generate::wiring(a, runtime).map_err(|e| format!("{e}\nfw: nothing was built."))?;
    if !wiring.gateway.value {
        return Err("fw: this project has no gateway. Write `gateway: true` in firmware.yaml, run fw generate, and build again.".into());
    }
    let code = gate(a)?;
    if code != 0 {
        say.stop("fw: the build stops: the generated files are not current. Run `fw generate` and build again.");
        return Ok(code);
    }
    let runtime = runtime.ok_or("fw: runtime-cpp is missing: set TPP_RUNTIME or pass --runtime DIR, the checkout that holds link/ and firmware/.")?;
    let tools = find(&["cargo"], &a.flags, &place)?;
    let project = std::path::absolute(&a.project).map_err(|e| format!("fw: project: {e}"))?;
    let out = project.join("build/gateway");
    real(&project, &out)?;
    link(&project, runtime)?;
    warn(&wiring, say);
    let s = |p: PathBuf| p.display().to_string();
    let mut args = vec![
        "build".to_owned(),
        "--locked".into(),
        "--manifest-path".into(),
        s(project.join("gen/gateway/Cargo.toml")),
        "--target-dir".into(),
        s(out.clone()),
    ];
    if a.release {
        args.push("--release".into());
    }
    say.line("fw: building the gateway with cargo. The first time it downloads the crates that Cargo.lock names, and takes minutes.");
    Call::new("build the gateway", tools.need("cargo")?, args, &project).exec()?;
    let kind = if a.release { "release" } else { "debug" };
    let made = out.join(kind).join(format!("{}_gateway", wiring.name));
    if !made.is_file() {
        return Err(format!("fw: cargo made no `{}`.", made.display()));
    }
    say.line(format!(
        "fw: built {}. Run it with LISTEN_PORT SERIAL_PORT; it listens on this computer only.",
        made.display()
    ));
    Ok(0)
}

/// Runs `fw build --gateway` with the real gate.
pub fn run(a: &Args, exe_dir: Option<&Path>, env: &dyn Fn(&str) -> Option<String>) -> R<i32> {
    let gate = crate::build::generate_gate(exe_dir, env);
    build(a, exe_dir, env, &gate, &mut Say::new(true))
}
