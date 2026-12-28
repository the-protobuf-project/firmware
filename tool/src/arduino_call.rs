//! The tools of an Arduino build and the call of arduino-cli: offline, with
//! settings, downloads and a cache of its own inside the build folder.

use crate::arduino_core::Core;
use crate::arduino_lines::plain;
use crate::arduino_manifest::{Manifest, read};
use crate::call::Call;
use crate::find::Tools;
use crate::fsx::R;
use std::path::{Path, PathBuf};

/// The ids of the tools that an Arduino build looks for.
pub const ARDUINO_NEEDS: &[&str] = &[
    "arduino-cli",
    "arduino-data",
    "arduino-core",
    "arduino-core-libs",
    "arduino-compiler",
    "arduino-esptool",
    "arduino-options",
    "arduino-libraries",
    "runtime",
    "nanopb-dir",
];

/// The tools of an Arduino build, found, with the manifest of the board.
pub struct Arduino {
    cli: PathBuf,
    data: PathBuf,
    /// The core.
    pub core: Core,
    /// The manifest of the board.
    pub manifest: Manifest,
    options: String,
    /// The runtime-cpp checkout.
    pub runtime: PathBuf,
    /// The nanopb folder.
    pub nanopb: PathBuf,
    /// The folder of --arduino-libraries.
    pub extra: Option<PathBuf>,
}

/// Joins the board options of the manifest and those of the person. One that the manifest sets is not changed: the firmware counts on it.
fn options(m: &Manifest, more: Option<&Path>) -> R<String> {
    let mut all = m.options.clone();
    let more = more.map(|p| p.display().to_string()).unwrap_or_default();
    for o in more.split(',').map(str::trim).filter(|o| !o.is_empty()) {
        let (k, v) = o.split_once('=').unwrap_or((o, ""));
        if !plain(k, "_") || !plain(v, "_.-") {
            return Err(format!("fw: --arduino-options: `{o}` must be KEY=VALUE."));
        }
        if let Some(have) = all.iter().find(|h| h.split('=').next() == Some(k)) {
            return Err(format!(
                "fw: --arduino-options: `{k}` is there already, as `{have}`."
            ));
        }
        all.push(o.to_owned());
    }
    Ok(all.join(","))
}

impl Arduino {
    /// Reads the tools found and the manifest of the board.
    pub fn from(t: &Tools, board: &str) -> R<Arduino> {
        let runtime = t.get("runtime").ok_or("fw: the Arduino build takes its libraries from the runtime-cpp checkout. Set TPP_RUNTIME or pass --runtime PATH.")?;
        let manifest = read(runtime, board)?;
        Ok(Arduino {
            cli: t.need("arduino-cli")?.to_path_buf(),
            data: t.need("arduino-data")?.to_path_buf(),
            core: Core::locate(t)?,
            options: options(&manifest, t.get("arduino-options"))?,
            manifest,
            runtime: runtime.to_path_buf(),
            nanopb: t.need("nanopb-dir")?.to_path_buf(),
            extra: t.get("arduino-libraries").map(Path::to_path_buf),
        })
    }

    /// The settings of arduino-cli, each with its variable: a variable of the person's shell would win over the file, so fw sets both.
    fn settings(&self, out: &Path) -> [(&'static str, &'static str, String); 6] {
        let s = |p: &Path| p.display().to_string();
        [
            (
                "directories.data",
                "ARDUINO_DIRECTORIES_DATA",
                s(&self.data),
            ),
            ("directories.user", "ARDUINO_DIRECTORIES_USER", s(out)),
            (
                "directories.downloads",
                "ARDUINO_DIRECTORIES_DOWNLOADS",
                s(&out.join("downloads")),
            ),
            (
                "build_cache.path",
                "ARDUINO_BUILD_CACHE_PATH",
                s(&out.join("cache")),
            ),
            (
                "updater.enable_notification",
                "ARDUINO_UPDATER_ENABLE_NOTIFICATION",
                "false".into(),
            ),
            ("metrics.enabled", "ARDUINO_METRICS_ENABLED", "false".into()),
        ]
    }

    /// The text of arduino-cli.yaml. JSON is YAML too, and it quotes every path.
    pub fn settings_file(&self, out: &Path) -> String {
        let mut text = String::from("# Written by fw build.\n");
        for (key, _, value) in self.settings(out) {
            let (group, name) = key.split_once('.').unwrap_or((key, ""));
            let value = if value == "false" {
                value
            } else {
                format!("{value:?}")
            };
            let head = format!("{group}:\n");
            if !text.contains(&head) {
                text.push_str(&head);
            }
            text.push_str(&format!("  {name}: {value}\n"));
        }
        text
    }

    /// The call that compiles the sketch. `clean` compiles everything again.
    pub fn call(&self, name: &str, out: &Path, clean: bool) -> Call {
        let mut args: Vec<String> = ["compile", "--no-color", "--config-file"]
            .map(Into::into)
            .into();
        args.push(out.join("arduino-cli.yaml").display().to_string());
        args.extend(["--fqbn".into(), self.core.fqbn().into()]);
        if !self.options.is_empty() {
            args.extend(["--board-options".into(), self.options.clone()]);
        }
        for p in &self.core.properties {
            args.extend(["--build-property".into(), p.clone()]);
        }
        args.extend(["--build-path".into(), out.join("out").display().to_string()]);
        if clean {
            args.push("--clean".into());
        }
        args.push(out.join(name).display().to_string());
        let mut env: Vec<(String, String)> =
            ["HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"]
                .map(|k| (k.to_owned(), "http://127.0.0.1:9".to_owned()))
                .into();
        env.push(("NO_PROXY".into(), String::new()));
        env.extend(self.settings(out).map(|(_, k, v)| (k.to_owned(), v)));
        Call::new("build the sketch with arduino-cli", &self.cli, args, out).with_env(env)
    }
}
