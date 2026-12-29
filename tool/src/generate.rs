//! `fw generate`: reads firmware.yaml, makes everything in a staging folder,
//! then either writes it into the project or, with `--check`, compares it.

use crate::args::Args;
use crate::find::{Tools, Where, find};
use crate::fsx::{self, R, Scratch, io};
use crate::layout::Layout;
use crate::specs_gateway::GATEWAY_NEEDS;
use crate::stage::Job;
use crate::variant::Variant;
use protoc_gen_firmware::generate::{Params, load};
use std::fs;
use std::path::Path;

/// The ids of the tools that generation needs.
pub const NEEDS: &[&str] = &[
    "protoc",
    "protoc-gen-link",
    "protoc-gen-firmware",
    "nanopb-dir",
    "python",
    "inc-google",
    "inc-buf",
    "fw-proto",
    "runtime",
];

/// Reads and checks the firmware file of the command with the plugin's code. The error is every finding, one per line.
pub fn wiring(
    a: &Args,
    runtime: Option<&Path>,
) -> Result<protoc_gen_firmware::model::Wiring, String> {
    load(&Params {
        wiring: Variant::of(a)?.shown(&a.project),
        contract: None,
        runtime: runtime.map(|r| r.display().to_string()),
        release: a.release,
    })
}

/// Makes the scratch folder (TPP_SCRATCH, or one in the temporary folder).
fn scratch(env: &dyn Fn(&str) -> Option<String>) -> R<Scratch> {
    let base = env("TPP_SCRATCH").map_or_else(
        || std::env::temp_dir().join(format!("fw-{}", std::process::id())),
        Into::into,
    );
    let base = std::path::absolute(base).map_err(|e| format!("fw: scratch folder: {e}"))?;
    io(
        "remove",
        &base,
        fs::remove_dir_all(&base).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        }),
    )?;
    io(
        "make the folder",
        &base.join("stage"),
        fs::create_dir_all(base.join("stage")),
    )?;
    Ok(Scratch(base))
}

/// Runs the command. Returns the exit code: 0 fine, 1 refused or stale.
pub fn run(a: &Args, exe_dir: Option<&Path>, env: &dyn Fn(&str) -> Option<String>) -> R<i32> {
    let w = Where {
        project: &a.project,
        exe_dir,
        env,
    };
    let tools: Tools = find(NEEDS, &a.flags, &w)?;
    let runtime = tools.get("runtime");
    let variant = Variant::of(a)?;
    variant.lock(a.update_lock)?;
    let wiring = match wiring(a, runtime) {
        Ok(w) => w,
        Err(findings) => {
            eprintln!(
                "{findings}\nfw: {} is refused; nothing was written.",
                if findings.starts_with("config/") {
                    "config/".to_owned()
                } else {
                    variant.file()
                }
            );
            return Ok(1);
        }
    };
    let tools = if wiring.gateway.value {
        find(&[NEEDS, GATEWAY_NEEDS].concat(), &a.flags, &w)?
    } else {
        tools
    };
    let scratch = scratch(env)?;
    let stage = scratch.0.join("stage");
    let project = std::path::absolute(&a.project).map_err(|e| format!("fw: project: {e}"))?;
    if wiring.config.is_some() && variant.own_gen().is_some() {
        return Err("fw: --wiring is for a project without config/. In this one the ini files make the difference: config/bluetooth.ini, for example.".into());
    }
    let update_lock = a.update_lock && !wiring.proto.is_empty(); // without a proto the lock is the standard one
    let job = Job {
        project: &project,
        stage: &stage,
        tools: &tools,
        update_lock,
        release: a.release,
        file: &variant.file(),
        name: &wiring.name,
        proto: &wiring.proto,
        device_service: wiring.device_service,
        gateway: wiring.gateway.value,
    };
    if let Err(e) = job.all() {
        // In --check, a lock that Link's plugin refuses is a lock that is not current.
        if a.check && e.contains("link.lock") {
            eprintln!("{e}\nfw: link.lock is not current.");
            return Ok(1);
        }
        return Err(e);
    }
    let layout = Layout::stage(&wiring, &stage, tools.need("nanopb-dir")?)?;
    if let Some(l) = layout.as_ref().filter(|_| !a.check) {
        l.refuse(&project)?;
    }
    if let Some(own) = variant.own_gen() {
        return variant.settle(&stage, &project, &own, a.check);
    }
    let (made, have) = (stage.join("gen"), project.join("gen"));
    if a.check {
        let mut stale = fsx::diff(&made, &have, "gen/")?;
        stale.extend(layout.iter().flat_map(|l| l.stale(&project)));
        stale.iter().for_each(|l| eprintln!("{l}"));
        println!(
            "{}",
            if stale.is_empty() {
                "fw: gen/ and link.lock are current.".to_owned()
            } else {
                format!(
                    "fw: {} file(s) not current. Run `fw generate`.",
                    stale.len()
                )
            }
        );
        return Ok(i32::from(!stale.is_empty()));
    }
    io(
        "remove",
        &have,
        fs::remove_dir_all(&have).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        }),
    )?;
    fsx::copy_tree(&made, &have)?;
    let lock = stage.join("link.lock.out");
    if update_lock {
        io(
            "write",
            &project.join("link.lock"),
            fs::copy(&lock, project.join("link.lock")),
        )?;
    }
    let beside = match &layout {
        Some(l) => format!(" and {} build files beside it", l.write(&project)?),
        None => String::new(),
    };
    println!(
        "fw: wrote {} files into gen/{beside}.",
        fsx::files(&have)?.len()
    );
    Ok(0)
}
