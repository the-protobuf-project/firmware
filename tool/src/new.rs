//! `fw new NAME`: a project that builds at once. It writes the files of the
//! owner, once, then runs the generation, which writes everything else.

use crate::args::{Args, Cmd};
use crate::find::{Where, find};
use crate::fsx::{R, io};
use crate::generate;
use crate::new_files::{Wish, files};
use protoc_gen_firmware::error::Loc;
use protoc_gen_firmware::framework::{ARDUINO, ESP_IDF};
use protoc_gen_firmware::names::{Kind, check};
use std::fs;
use std::path::Path;

/// Why a project for Arduino is not a PlatformIO project.
const NO_PIO: &str = "fw: a project for Arduino has no platformio.ini and no config/: PlatformIO's own Arduino is 2.0.17, and its compiler is too old for the C++20 of the library.\nfw: `fw build` and `fw flash` build it in fw's own way, with arduino-cli and Espressif's core 4.0.0. For PlatformIO, Bluetooth and config/, leave --framework out (ESP-IDF).";

/// Reads a flag that takes one of these words; the first is the default.
fn one<'a>(a: &'a Args, flag: &str, words: &[&'static str]) -> R<&'a str>
where
    'static: 'a,
{
    match a.flags.get(flag) {
        None => Ok(words[0]),
        Some(v) if words.contains(&v.as_str()) => Ok(v),
        Some(v) => Err(format!(
            "fw: --{flag} is one of {}, not `{v}`.",
            words.join(", ")
        )),
    }
}

/// Checks the wish.
fn wish(a: &Args) -> R<Wish<'_>> {
    let name = a.flags.get("name").ok_or(
        "fw: fw new needs a name: fw new NAME [--board esp32s3] [--language cpp|c] [--framework esp-idf|arduino] [--gateway].",
    )?;
    let at = Loc {
        file: "fw new NAME".into(),
        line: 1,
        col: 0,
    };
    if let Some(e) = check(Kind::Project, &at, "NAME", name) {
        return Err(format!(
            "fw: {}",
            e.to_string().trim_start_matches("fw new NAME:1: ")
        ));
    }
    if name == "led" {
        return Err("fw: NAME cannot be `led`: the service would have the name of the message Led that the project starts with.".into());
    }
    one(a, "board", &["esp32s3"])?;
    Ok(Wish {
        name,
        language: one(a, "language", &["cpp", "c"])?,
        framework: one(a, "framework", &[ESP_IDF, ARDUINO])?,
        gateway: a.gateway,
    })
}

/// Writes a file that is not there yet.
fn put(path: &Path, text: &str) -> R<()> {
    if let Some(dir) = path.parent() {
        io("make the folder", dir, fs::create_dir_all(dir))?;
    }
    let made = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path);
    io(
        "write",
        path,
        made.and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes())),
    )
}

/// Runs the command. Returns the exit code.
pub fn run(a: &Args, exe_dir: Option<&Path>, env: &dyn Fn(&str) -> Option<String>) -> R<i32> {
    let w = wish(a)?;
    let project = match a.project.as_path() {
        p if p == Path::new(".") => Path::new(w.name).to_path_buf(),
        p => p.to_path_buf(),
    };
    if fs::read_dir(&project).map_or(project.exists(), |mut d| d.next().is_some()) {
        return Err(format!(
            "fw: `{}` is there and not empty. fw new writes into a new folder; choose another NAME or --project DIR.",
            project.display()
        ));
    }
    for (path, text) in files(&w) {
        put(&project.join(path), &text)?;
    }
    let mut g = a.clone();
    (g.cmd, g.project, g.update_lock) = (Cmd::Generate, project.clone(), true);
    g.flags
        .retain(|k, _| !["name", "board", "language", "framework"].contains(&k.as_str()));
    let place = Where {
        project: &project,
        exe_dir,
        env,
    };
    let own = find(&["runtime"], &g.flags, &place)?;
    if let Some(r) = own.get("runtime").filter(|_| w.framework == ESP_IDF) {
        // Only for this computer (git ignores it): PlatformIO then uses the same runtime-cpp as fw, and downloads none.
        let text = format!(
            "; This computer only; git ignores this file. PlatformIO uses this runtime-cpp and downloads none.\n[env:esp32s3]\nlib_deps = symlink://{}\n",
            r.display()
        );
        put(&project.join("config/local.ini"), &text)?;
    }
    let shown = project.display();
    let made = generate::run(&g, exe_dir, env).map_err(|e| {
        format!("{e}\nfw: your files are in `{shown}`, but the generated ones are not made yet. When the above is right: fw generate --update-lock --project {shown}")
    })?;
    if made != 0 {
        return Ok(made);
    }
    if w.framework == ARDUINO {
        println!("{NO_PIO}");
        println!(
            "fw: `{shown}` is ready. Check the pin of the LED in firmware.yaml, then: cd {shown} && fw build"
        );
    } else {
        println!(
            "fw: `{shown}` is ready. Check the pin of the LED in firmware.yaml, then: cd {shown} && fw test && pio run   (or fw build)"
        );
    }
    Ok(0)
}
