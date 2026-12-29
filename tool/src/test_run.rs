//! `fw test`: the project on this computer. It builds host/, which fw generate
//! writes for a project with config/, and runs the tests of the owner.

use crate::args::Args;
use crate::build::{Gate, real};
use crate::call::{Call, Say};
use crate::find::{Where, find};
use crate::fsx::{R, io};
use crate::layout::has_config;
use std::fs;
use std::path::Path;

/// Builds and runs the tests. Returns the exit code: 0 when all passed, 1 for stale files.
pub fn test(
    a: &Args,
    exe_dir: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
    gate: Gate,
    say: &mut Say,
) -> R<i32> {
    let project = std::path::absolute(&a.project).map_err(|e| format!("fw: project: {e}"))?;
    if !has_config(&project) {
        return Err("fw: fw test is for a project with the folder config/ (fw new makes one). This one has its own computer build: see its README.".into());
    }
    let code = gate(a)?;
    if code != 0 {
        say.stop("fw: no test ran: the generated files are not current. Run `fw generate` first.");
        return Ok(code);
    }
    let w = Where {
        project: &a.project,
        exe_dir,
        env,
    };
    let tools = find(&["cmake", "runtime"], &a.flags, &w)?;
    let runtime = tools.get("runtime").ok_or(
        "fw: runtime-cpp is missing: set TPP_RUNTIME or pass --runtime DIR, the checkout that holds link/ and firmware/.",
    )?;
    let s = |p: &Path| p.display().to_string();
    let (cmake, out) = (tools.need("cmake")?, project.join("build/host"));
    real(&project, &out)?;
    let config = protoc_gen_firmware::config::load(&s(&project.join("firmware.yaml")))?;
    let config = config.ok_or("fw: the folder config/ is gone.")?;
    let encrypted = config.get("encryption", "enabled") == "yes";
    crate::key::ready(&project, &out, encrypted, say)?;
    io("make the folder", &out, fs::create_dir_all(&out))?;
    let mut configure = vec![
        "-S".to_owned(),
        s(&project.join("host")),
        "-B".into(),
        s(&out),
        format!("-DTPP_RUNTIME_CPP={}", s(runtime)),
    ];
    configure.extend(
        config
            .defines()
            .into_iter()
            .filter(|d| d.contains("_ENCRYPTION_")),
    );
    if encrypted {
        let idf = find(&["idf-path"], &a.flags, &w)?; // its Mbed TLS 4 is the cryptography of the computer too
        let tls = idf.need("idf-path")?.join("components/mbedtls/mbedtls");
        configure.push(format!("-DTPP_MBEDTLS4_DIR={}", s(&tls)));
    }
    say.line(format!(
        "fw: building the project for this computer into {}",
        out.display()
    ));
    Call::new("configure the computer build", cmake, configure, &project).exec()?;
    let mut build = vec!["--build".to_owned(), s(&out)];
    if env("CMAKE_BUILD_PARALLEL_LEVEL").is_none() {
        let jobs = std::thread::available_parallelism().map_or(1, usize::from);
        build.extend(["--parallel".to_owned(), jobs.to_string()]);
    }
    Call::new("build it", cmake, build, &project).exec()?;
    let run = [
        "--build".to_owned(),
        s(&out),
        "--target".into(),
        "test".into(),
    ];
    let show = vec![("CTEST_OUTPUT_ON_FAILURE".to_owned(), "1".to_owned())];
    let done = Call::new("run the tests", cmake, run.into(), &project)
        .with_env(show)
        .exec()?;
    say.line(done.stdout.trim_end());
    Ok(0)
}

/// Runs `fw test` with the real gate.
pub fn run(a: &Args, exe_dir: Option<&Path>, env: &dyn Fn(&str) -> Option<String>) -> R<i32> {
    let gate = crate::build::generate_gate(exe_dir, env);
    test(a, exe_dir, env, &gate, &mut Say::new(true))
}
