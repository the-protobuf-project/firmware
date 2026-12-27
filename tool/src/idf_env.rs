//! The tools and the environment of an ESP-IDF build, set as Link's build.sh
//! for the ESP32-S3 sets them: offline, no component registry, no pip index,
//! a proxy that nobody listens on, no bytecode written beside the sources.

use crate::call::Call;
use crate::find::Tools;
use crate::fsx::R;
pub use crate::idf_entry::{ENTRY_NEEDS, IdfVerb, defines};
use std::path::{Path, PathBuf};

/// The ids of the tools that an ESP-IDF build needs.
pub const IDF_NEEDS: &[&str] = &[
    "idf-path",
    "xtensa-bin",
    "idf-python",
    "cmake",
    "ninja",
    "esptool",
    "esptool-dir",
    "esp-rom-elfs",
];

/// The tools of ESP-IDF, found.
#[derive(Clone, Debug)]
pub struct Idf {
    /// The ESP-IDF folder.
    pub path: PathBuf,
    /// The folder of the Xtensa compiler.
    pub xtensa: PathBuf,
    /// The Python of ESP-IDF's environment.
    pub python: PathBuf,
    /// cmake.
    pub cmake: PathBuf,
    /// ninja.
    pub ninja: PathBuf,
    /// Folders for PYTHONPATH (esptool as a module), as given.
    pub esptool_dir: Option<String>,
    /// ROM ELF files, if given.
    pub rom_elfs: Option<PathBuf>,
}

impl Idf {
    /// Reads the tools found. The ones that must be there are checked by `find`.
    pub fn from(t: &Tools) -> R<Idf> {
        let p = |id: &str| t.need(id).map(Path::to_path_buf);
        Ok(Idf {
            path: p("idf-path")?,
            xtensa: p("xtensa-bin")?,
            python: p("idf-python")?,
            cmake: p("cmake")?,
            ninja: p("ninja")?,
            esptool_dir: t.get("esptool-dir").map(|d| d.display().to_string()),
            rom_elfs: t.get("esp-rom-elfs").map(Path::to_path_buf),
        })
    }

    /// The variables of the build, with the Python bytecode cache in `out`.
    pub fn env(&self, out: &Path) -> Vec<(String, String)> {
        let dir = |p: &Path| {
            p.parent()
                .map_or(String::new(), |d| d.display().to_string())
        };
        let proxy = "http://127.0.0.1:9";
        let path = [
            self.xtensa.display().to_string(),
            dir(&self.cmake),
            dir(&self.ninja),
            dir(&self.python),
            "/usr/bin:/bin:/usr/sbin:/sbin".to_owned(),
        ]
        .join(":");
        let mut v: Vec<(&str, String)> = vec![
            ("IDF_PATH", self.path.display().to_string()),
            ("IDF_COMPONENT_MANAGER", "0".into()),
            ("PYTHONDONTWRITEBYTECODE", "1".into()),
            ("PLATFORMIO_OFFLINE", "1".into()),
            ("PIP_NO_INDEX", "1".into()),
            ("NO_PROXY", String::new()),
            (
                "PYTHONPYCACHEPREFIX",
                out.join(".pycache").display().to_string(),
            ),
            ("PATH", path),
        ];
        for k in ["HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"] {
            v.push((k, proxy.to_owned()));
        }
        if let Some(d) = &self.esptool_dir {
            v.push(("PYTHONPATH", d.clone()));
        }
        if let Some(d) = &self.rom_elfs {
            v.push(("ESP_ROM_ELF_DIR", d.display().to_string()));
        }
        v.into_iter().map(|(k, s)| (k.to_owned(), s)).collect()
    }

    /// The size tool of the Xtensa compiler.
    pub fn size_tool(&self) -> PathBuf {
        self.xtensa.join("xtensa-esp32s3-elf-size")
    }

    /// The call that configures the project in `entry` into `out` (ESP-IDF's own CMake).
    pub fn configure(
        &self,
        entry: &Path,
        out: &Path,
        defaults: &[PathBuf],
        defines: &[String],
    ) -> Call {
        let list: Vec<String> = defaults.iter().map(|d| d.display().to_string()).collect();
        let mut args = vec![
            "-G".to_owned(),
            "Ninja".into(),
            "-S".into(),
            entry.display().to_string(),
            "-B".into(),
            out.display().to_string(),
            "-DIDF_TARGET=esp32s3".into(),
            "-DPYTHON_DEPS_CHECKED=1".into(),
            format!("-DPYTHON={}", self.python.display()),
            format!("-DSDKCONFIG={}", out.join("sdkconfig").display()),
            format!("-DSDKCONFIG_DEFAULTS={}", list.join(";")),
        ];
        args.extend(defines.iter().cloned());
        Call::new("configure the ESP-IDF project", &self.cmake, args, entry).with_env(self.env(out))
    }

    /// A call of `idf.py` (run by the IDF Python) in the entry folder, on the build folder `out`.
    pub fn idf_py(&self, verb: IdfVerb, entry: &Path, out: &Path, port: &str) -> Call {
        let args = vec![
            self.path.join("tools/idf.py").display().to_string(),
            "-B".to_owned(),
            out.display().to_string(),
            "-p".into(),
            port.to_owned(),
            verb.name().to_owned(),
        ];
        let why = match verb {
            IdfVerb::Flash => "write the image with ESP-IDF's own flash command",
            IdfVerb::Monitor => "show the board's console",
        };
        Call::new(why, &self.python, args, entry)
            .with_env(self.env(out))
            .on_board()
    }

    /// The call that builds one target of the configured project in `out`.
    pub fn build(&self, entry: &Path, out: &Path, target: &str) -> Call {
        let args = vec![
            "--build".to_owned(),
            out.display().to_string(),
            "--target".into(),
            target.to_owned(),
        ];
        Call::new(
            &format!("build the target {target}"),
            &self.cmake,
            args,
            entry,
        )
        .with_env(self.env(out))
    }
}
