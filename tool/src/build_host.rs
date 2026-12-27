//! The host build of `fw build`: the computer build, plain cmake. The project's
//! CMake project for it is the folder `host/`; fw writes nothing into it.

use crate::buildinfo::BuildInfo;
use crate::call::{Call, Say};
use crate::fsx::{R, io};
use std::fs;
use std::path::Path;

/// The folder of the project that holds the host CMake project.
pub const ENTRY: &str = "host";

/// Configures and builds the host program; no size table (the computer has no flash).
pub fn build(
    project: &Path,
    name: &str,
    cmake: &Path,
    out: &Path,
    release: bool,
    say: &mut Say,
) -> R<BuildInfo> {
    let entry = project.join(ENTRY);
    if !entry.join("CMakeLists.txt").is_file() {
        return Err(format!(
            "fw: the project has no host entry: `{}` is missing. It is the CMake project of the computer build.",
            entry.join("CMakeLists.txt").display()
        ));
    }
    io("make the folder", out, fs::create_dir_all(out))?;
    let kind = if release { "Release" } else { "Debug" };
    let s = |p: &Path| p.display().to_string();
    let configure = vec![
        "-S".to_owned(),
        s(&entry),
        "-B".into(),
        s(out),
        format!("-DCMAKE_BUILD_TYPE={kind}"),
    ];
    say.line(format!(
        "fw: configuring the host build ({kind}) into {}",
        out.display()
    ));
    Call::new("configure the host build", cmake, configure, &entry).exec()?;
    say.line("fw: building");
    let build = vec!["--build".to_owned(), s(out)];
    Call::new("build the host program", cmake, build, &entry).exec()?;
    say.line("fw: the host build has no flash, so there is no size table.");
    let info = BuildInfo {
        name: name.to_owned(),
        board: "host".into(),
        framework: "host".into(),
        chip: "host".into(),
        flash_size: 0,
        release,
        image: false,
        out: out.to_path_buf(),
    };
    info.write()?;
    Ok(info)
}
