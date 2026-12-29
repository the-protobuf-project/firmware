//! The ESP-IDF build of `fw build`: the cmake and ninja calls of the T2 recipe,
//! with every path from a flag or a variable, into `build/BOARD-FRAMEWORK/`.
//! The CMake entry is the project's own folder `esp-idf/`, or, with config/, the one that fw generate writes (layout.rs).

use crate::buildinfo::{BuildInfo, json_field, parse_size, sdk_value};
use crate::call::Say;
use crate::fsx::{R, io};
use crate::idf_env::Idf;
use std::fs;
use std::path::{Path, PathBuf};

/// The folder of the project that holds the ESP-IDF CMake project, in a project without config/.
pub const ENTRY: &str = "esp-idf";

/// The folder of the ESP-IDF CMake project, there or not: the project itself when fw writes the build files.
pub fn folder(project: &Path) -> PathBuf {
    if crate::layout::has_config(project) {
        project.to_path_buf()
    } else {
        project.join(ENTRY)
    }
}

/// What a build of one project is called for: the paths, and the options.
pub struct Job<'a> {
    /// The project folder.
    pub project: &'a Path,
    /// The project name.
    pub name: &'a str,
    /// The build folder.
    pub out: &'a Path,
    /// True for a release build.
    pub release: bool,
    /// The files of sdkconfig defaults, in the order they are passed.
    pub defaults: &'a [PathBuf],
    /// True when ESP-IDF's own image step (the `all` target) must run too.
    pub image: bool,
    /// The -D variables for the entry (where runtime-cpp and nanopb are).
    pub defines: &'a [String],
}

/// Returns the entry folder, or says what is missing.
pub fn entry(project: &Path) -> R<PathBuf> {
    let e = folder(project);
    if e.join("CMakeLists.txt").is_file() {
        return Ok(e);
    }
    Err(format!(
        "fw: the project has no ESP-IDF entry: `{}` is missing. It is the CMake project of the image (its own CMakeLists.txt and sdkconfig.defaults).",
        e.join("CMakeLists.txt").display()
    ))
}

/// Configures and builds, prints the sizes and writes `fw-build.json`.
pub fn build(j: &Job, idf: &Idf, say: &mut Say) -> R<BuildInfo> {
    let entry = entry(j.project)?;
    io("make the folder", j.out, fs::create_dir_all(j.out))?;
    say.line(format!(
        "fw: configuring (ESP-IDF, offline) into {}",
        j.out.display()
    ));
    idf.configure(&entry, j.out, j.defaults, j.defines).exec()?;
    let desc = j.out.join("project_description.json");
    let text = io("read", &desc, fs::read_to_string(&desc))?;
    let elf = json_field(&text, "project_name")
        .map(|n| format!("{n}.elf"))
        .ok_or(format!("fw: `{}` has no project_name.", desc.display()))?;
    let target = if j.image { "all" } else { elf.as_str() };
    say.line(format!(
        "fw: building {target} (this takes minutes the first time)"
    ));
    idf.build(&entry, j.out, target).exec().map_err(|e| {
        if j.image {
            format!("{e}\nfw: the image step is ESP-IDF's own and ESP-IDF 6.1 wants esptool 5.x. If the error above is about esptool's arguments, the esptool that ESP-IDF's Python finds is older (README, \"The esptool question\").")
        } else {
            e
        }
    })?;
    let elf_path = j.out.join(&elf);
    if !elf_path.is_file() {
        return Err(format!(
            "fw: the build ended but `{}` is not there.",
            elf_path.display()
        ));
    }
    let bin = j.out.join(format!("{}.bin", elf.trim_end_matches(".elf")));
    if j.image && !bin.is_file() {
        return Err(format!(
            "fw: the build ended but the image `{}` is not there.",
            bin.display()
        ));
    }
    let size = crate::call::Call::new(
        "print the sizes",
        &idf.size_tool(),
        vec![elf_path.display().to_string()],
        j.out,
    );
    say.line(size.exec()?.stdout.trim_end());
    let cfg = io(
        "read",
        &j.out.join("sdkconfig"),
        fs::read_to_string(j.out.join("sdkconfig")),
    )?;
    let chip = sdk_value(&cfg, "CONFIG_IDF_TARGET").unwrap_or_default();
    let flash = sdk_value(&cfg, "CONFIG_ESPTOOLPY_FLASHSIZE").and_then(|s| parse_size(&s));
    let info = BuildInfo {
        name: j.name.to_owned(),
        board: "esp32s3".into(),
        framework: "esp-idf".into(),
        chip,
        flash_size: flash.ok_or("fw: sdkconfig has no CONFIG_ESPTOOLPY_FLASHSIZE.")?,
        release: j.release,
        image: j.image,
        out: j.out.to_path_buf(),
    };
    info.write()?;
    Ok(info)
}
