//! `fw build`: checks that the generated files are current (the stale ones stop
//! the build), then runs the framework's own build for the build of firmware.yaml.

use crate::arduino_call::{ARDUINO_NEEDS, Arduino};
use crate::args::{Args, Cmd};
use crate::buildinfo::BuildInfo;
use crate::call::Say;
use crate::find::{Where, find};
use crate::fsx::R;
use crate::generate;
use crate::idf_env::{ENTRY_NEEDS, IDF_NEEDS, Idf, defines};
use crate::variant::Variant;
use crate::{build_host, build_idf};
use std::path::{Path, PathBuf};

/// How a build ended.
pub enum Built {
    /// The build is made; this is what it left.
    Done(BuildInfo),
    /// The command stops with this exit code (the reason was said).
    Stop(i32),
}

/// What `fw generate --check` says: 0 when `gen/` and `link.lock` are current.
pub type Gate<'a> = &'a dyn Fn(&Args) -> R<i32>;

/// The real gate: `fw generate --check` on the same project.
pub fn generate_gate<'a>(
    exe_dir: Option<&'a Path>,
    env: &'a dyn Fn(&str) -> Option<String>,
) -> impl Fn(&Args) -> R<i32> + 'a {
    move |a: &Args| {
        let mut g = a.clone();
        g.cmd = Cmd::Generate;
        g.check = true;
        generate::run(&g, exe_dir, env)
    }
}

/// The command to run when generated files are stale, as the user would type it.
fn hint(project: &Path, variant: &Variant) -> String {
    if project == Path::new(".") {
        format!("fw generate{}", variant.flag())
    } else {
        format!(
            "fw generate --project {}{}",
            project.display(),
            variant.flag()
        )
    }
}

/// Refuses a build folder that is a link: fw writes and removes files there, and the save of a board goes there too.
pub fn real(project: &Path, out: &Path) -> R<()> {
    match [&project.join("build"), out]
        .iter()
        .find(|p| p.is_symlink())
    {
        Some(p) => Err(format!(
            "fw: `{}` is a link. fw writes and removes files in it, so it must be a folder of its own. Remove the link (what it names is not touched) and run fw again.",
            p.display()
        )),
        None => Ok(()),
    }
}

/// Builds the project. `image` asks for the flashable image too.
pub fn make(
    a: &Args,
    exe_dir: Option<&Path>,
    env: &dyn Fn(&str) -> Option<String>,
    gate: Gate,
    image: bool,
    say: &mut Say,
) -> R<Built> {
    let variant = Variant::of(a)?;
    let code = gate(a)?;
    if code != 0 {
        say.stop(format!(
            "fw: the build stops: the generated files are not current. Run `{}` and build again.",
            hint(&a.project, &variant)
        ));
        return Ok(Built::Stop(code));
    }
    let w = Where {
        project: &a.project,
        exe_dir,
        env,
    };
    let runtime = find(&["runtime"], &a.flags, &w)?;
    let wiring = match generate::wiring(a, runtime.get("runtime")) {
        Ok(w) => w,
        Err(findings) => {
            say.stop(format!(
                "{findings}\nfw: {} is refused; nothing was built.",
                variant.file()
            ));
            return Ok(Built::Stop(1));
        }
    };
    let (board, framework) = (&wiring.build.board.value, &wiring.build.framework.value);
    variant.check(framework)?;
    let name = variant.build(board, framework);
    if let Some(want) = a.build.as_deref().filter(|w| *w != name) {
        return Err(format!(
            "fw: {} has the build `{name}`, not `{want}`. Use --build {name} or leave it out.",
            variant.file()
        ));
    }
    let project = std::path::absolute(&a.project).map_err(|e| format!("fw: project: {e}"))?;
    let out: PathBuf = project.join("build").join(&name);
    real(&project, &out)?;
    crate::key::ready(
        &project,
        &out,
        protoc_gen_firmware::encryption::is_on(&wiring),
        say,
    )?;
    let info = match framework.as_str() {
        "host" => {
            let tools = find(&["cmake"], &a.flags, &w)?;
            let cmake = tools.need("cmake")?;
            build_host::build(&project, &wiring.name, cmake, &out, a.release, say)?
        }
        "esp-idf" if board == "esp32s3" => {
            let ids: Vec<&str> = [IDF_NEEDS, ENTRY_NEEDS].concat();
            let tools = find(&ids, &a.flags, &w)?;
            let mut defines = defines(&tools);
            variant.define(&mut defines);
            defines.extend(wiring.config.iter().flat_map(|c| c.defines()));
            let entry = build_idf::folder(&project);
            let job = build_idf::Job {
                project: &project,
                name: &wiring.name,
                out: &out,
                release: a.release,
                defaults: &variant.defaults(&entry, a.release),
                image,
                defines: &defines,
            };
            build_idf::build(&job, &Idf::from(&tools)?, say)?
        }
        "arduino" => {
            let tools = find(ARDUINO_NEEDS, &a.flags, &w)?;
            let arduino = Arduino::from(&tools, board)?;
            arduino.build(&project, &wiring, &out, a.release, say)?
        }
        _ => {
            return Err(format!(
                "fw: fw does not build the board `{board}` with `{framework}` yet. It builds esp32s3 with esp-idf or arduino, and host."
            ));
        }
    };
    say.line(format!("fw: built {name} into {}", info.out.display()));
    Ok(Built::Done(info))
}

/// Runs `fw build`. Returns the exit code.
pub fn run(a: &Args, exe_dir: Option<&Path>, env: &dyn Fn(&str) -> Option<String>) -> R<i32> {
    if a.gateway {
        return crate::build_gateway::run(a, exe_dir, env);
    }
    let gate = generate_gate(exe_dir, env);
    match make(a, exe_dir, env, &gate, a.image, &mut Say::new(true))? {
        Built::Done(_) => Ok(0),
        Built::Stop(code) => Ok(code),
    }
}
