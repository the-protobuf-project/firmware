//! The generation steps, in the order of the old shell script. Everything is made in a
//! staging folder (the scratch folder's `stage/`), never in the project, so a
//! failed run leaves gen/ as it was and `--check` has something to compare.
//! Every program runs with the project as its working folder, so the paths in
//! its messages are the project's own (`link.yaml`, `firmware.yaml`).

use crate::find::Tools;
use crate::fsx::{self, R, io};
use crate::run::run;
use crate::standard::DEVICE_PROTO;
use std::fs;
use std::path::{Path, PathBuf};

/// The wrapper text of `protoc-gen-nanopb`: runs nanopb's plugin entry with the given Python.
const WRAPPER: &str = "#!/bin/sh\nexec \"PY\" -B -c 'import sys; sys.path.insert(0,\"NANO/generator\"); from nanopb_generator import main_plugin; main_plugin()'\n";

/// What one generation needs to know.
pub struct Job<'a> {
    /// The project folder.
    pub project: &'a Path,
    /// The staging folder: gen/ is made inside it.
    pub stage: &'a Path,
    /// The tools found.
    pub tools: &'a Tools,
    /// True when the plugin may append rows to link.lock.
    pub update_lock: bool,
    /// True for a release build.
    pub release: bool,
    /// The firmware file, relative to the project: `firmware.yaml`, or the one of `--wiring`.
    pub file: &'a str,
    /// The project's name (firmware.yaml).
    pub name: &'a str,
    /// The project's proto file relative to the project (firmware.yaml, `proto:`); empty when it has none.
    pub proto: &'a str,
    /// True when the device answers the standard service (firmware.yaml, `device_service:`).
    pub device_service: bool,
    /// True when the project has a gateway (firmware.yaml, `gateway:`).
    pub gateway: bool,
}

impl Job<'_> {
    /// The tool path, or the message that it was not looked for.
    pub(crate) fn t(&self, id: &str) -> R<PathBuf> {
        self.tools.need(id).map(Path::to_path_buf)
    }

    /// The proto file relative to the include folder `proto/`.
    pub(crate) fn proto_rel(&self) -> R<String> {
        self.proto.strip_prefix("proto/").map(str::to_owned).ok_or(format!(
            "fw: firmware.yaml says proto: {}; it must be below proto/ (such as proto/{}/v1/{}.proto).",
            self.proto, self.name, self.name
        ))
    }

    /// The `-I` arguments.
    fn includes(&self) -> R<Vec<String>> {
        let s = |p: PathBuf| p.display().to_string();
        let gen_protos = s(self.stage.join("gen/protos"));
        Ok([
            if self.bare() {
                gen_protos.clone()
            } else {
                "proto".into()
            },
            gen_protos,
            s(self.t("inc-google")?),
            s(self.t("inc-buf")?),
        ]
        .into_iter()
        .flat_map(|p| ["-I".to_owned(), p])
        .collect())
    }

    /// Runs protoc with these plugin arguments (plugin option, out, opt) on the given files.
    pub(crate) fn protoc(&self, what: &str, extra: Vec<String>, files: &[String]) -> R<String> {
        let mut args = self.includes()?;
        args.extend(extra);
        args.extend(files.iter().cloned());
        let env = [("PYTHONDONTWRITEBYTECODE", "1")];
        run(what, &self.t("protoc")?, &args, self.project, &env, false)
            .map(|d| d.stderr)
            .map_err(|f| f.text)
    }

    /// Step 1: the standard protos, unpacked into gen/protos. Returns their names, sorted.
    fn unpack(&self) -> R<Vec<String>> {
        let src = self.t("fw-proto")?.join("tpp/firmware/v1");
        let dst = self.stage.join("gen/protos/tpp/firmware/v1");
        io("make the folder", &dst, fs::create_dir_all(&dst))?;
        for rel in fsx::files(&src)? {
            if rel.extension().is_some_and(|e| e == "proto") && rel.components().count() == 1 {
                io(
                    "copy to",
                    &dst.join(&rel),
                    fs::copy(src.join(&rel), dst.join(&rel)),
                )?;
            }
        }
        let all = fsx::files(&self.stage.join("gen/protos"))?;
        Ok(all.iter().map(|p| p.display().to_string()).collect())
    }

    /// Step 4: nanopb's generator, for the project's proto and, with the device service, the standard ones.
    fn nanopb(&self, std: &[String]) -> R<()> {
        let nano = self.t("nanopb-dir")?;
        let wrapper = self.stage.join("protoc-gen-nanopb");
        let text = WRAPPER
            .replace("PY", &self.t("python")?.display().to_string())
            .replace("NANO", &nano.display().to_string());
        io("write", &wrapper, fs::write(&wrapper, text))?;
        io(
            "make runnable",
            &wrapper,
            fs::set_permissions(
                &wrapper,
                std::os::unix::fs::PermissionsExt::from_mode(0o755),
            ),
        )?;
        let out = self.stage.join("gen/nanopb");
        io("make the folder", &out, fs::create_dir_all(&out))?;
        let skip = [
            "buf/validate/validate.proto",
            "google/api/annotations.proto",
            "google/api/client.proto",
            "google/api/field_behavior.proto",
            "google/api/resource.proto",
        ];
        let xs: String = skip.iter().map(|s| format!(" -x {s}")).collect();
        let opt = format!(
            "--nanopb_out=-I{}{xs}:{}",
            self.stage.join("gen/link").display(),
            out.display()
        );
        let plugin = format!("--plugin=protoc-gen-nanopb={}", wrapper.display());
        let said = self.protoc(
            "nanopb's generator",
            vec![plugin, opt],
            &self.messages(std)?,
        )?;
        // nanopb talks about buf/validate's own messages, which are excluded.
        said.lines()
            .filter(|l| !l.contains("Breaking circular dependency"))
            .for_each(|l| eprintln!("{l}"));
        Ok(())
    }

    /// Step 5: protoc-gen-firmware, the wiring table.
    fn firmware(&self) -> R<()> {
        let plugin = format!(
            "--plugin=protoc-gen-firmware={}",
            self.t("protoc-gen-firmware")?.display()
        );
        let contract = self.contract();
        let mut opt = format!("wiring={},contract={}", self.file, contract.display());
        if let Some(r) = self.tools.get("runtime") {
            opt.push_str(&format!(",runtime={}", r.display()));
        }
        if self.release {
            opt.push_str(",release=true");
        }
        let extra = vec![
            plugin,
            format!("--firmware_out={}", self.stage.display()),
            format!("--firmware_opt={opt}"),
        ];
        let mut files = self.own()?;
        if self.bare() {
            files.push(DEVICE_PROTO.to_owned()); // the plugin needs a file to run on
        }
        self.protoc("protoc-gen-firmware", extra, &files).map(drop)
    }

    /// Runs every step into the staging folder.
    pub fn all(&self) -> R<()> {
        let std = self.unpack()?;
        self.link(&std)?;
        self.nanopb(&std)?;
        self.firmware()?;
        if self.gateway { self.gateway() } else { Ok(()) }
    }
}
