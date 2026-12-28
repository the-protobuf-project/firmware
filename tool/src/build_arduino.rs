//! The Arduino build of `fw build`: lays the sketchbook out in
//! build/BOARD-arduino/, calls arduino-cli on it and prints the sizes.

use crate::arduino_call::Arduino;
use crate::arduino_core::TRIED;
use crate::arduino_image::Image;
use crate::arduino_layout::{Parts, build_opt, plan};
use crate::arduino_libs::find as find_libraries;
use crate::buildinfo::{BuildInfo, FILE, json_field, parse_size, sdk_value};
use crate::call::Say;
use crate::fsx::{R, io, write_new};
use protoc_gen_firmware::model::Wiring;
use protoc_gen_firmware::names::{Kind, problem};
use std::fs;
use std::path::Path;

impl Arduino {
    /// Lays out, compiles, prints the sizes and writes `fw-build.json`.
    pub fn build(
        &self,
        project: &Path,
        w: &Wiring,
        out: &Path,
        release: bool,
        say: &mut Say,
    ) -> R<BuildInfo> {
        let names: Vec<String> = w.libraries.iter().map(|l| l.value.clone()).collect();
        let libraries = find_libraries(&names, project, &self.core.path, self.extra.as_deref())?;
        let tree = plan(
            &self.manifest,
            &Parts {
                project,
                name: &w.name,
                device: w.device_service,
                runtime: &self.runtime,
                nanopb: &self.nanopb,
                libraries: &libraries,
            },
        )?;
        for name in ["", "out", "downloads", "cache", "arduino-cli.yaml", FILE] {
            let p = out.join(name);
            if p.is_symlink() || out.is_symlink() {
                return Err(format!(
                    "fw: `{}` is a link. fw writes the Arduino build into a folder of its own. Remove the link.",
                    p.display()
                ));
            }
        }
        io("make the folder", out, fs::create_dir_all(out))?;
        // The sketch folder of a project that was renamed since the last build is stale too.
        let old = fs::read_to_string(out.join(FILE))
            .ok()
            .and_then(|t| json_field(&t, "name"))
            .filter(|n| !n.is_empty() && problem(Kind::Project, n).is_none());
        let mut managed = vec![w.name.as_str(), "libraries"];
        managed.extend(old.as_deref().filter(|o| *o != w.name));
        let (written, removed) = tree.sync(out, &managed)?;
        let last = out.join("out/build_opt.h");
        if self.core.link(out)? && last.is_file() {
            io("remove", &last, fs::remove_file(&last))?; // another core: see `clean` below
        }
        let file = out.join("arduino-cli.yaml");
        write_new(&file, self.settings_file(out).as_bytes())?;
        say.line(format!(
            "fw: laid the sketchbook out in {} ({written} files written, {removed} removed)",
            out.display()
        ));
        if self.core.version != TRIED {
            say.line(format!(
                "fw: note: this is version {} of the Arduino core; fw was tried with {TRIED}.",
                self.core.version
            ));
        }
        // arduino-cli does not compile again when only the flags changed, so fw asks for it: the last build left its flags in out/.
        let clean = out.join("out").is_dir()
            && fs::read_to_string(&last).ok() != Some(build_opt(&self.manifest));
        say.line("fw: building with arduino-cli, offline (this takes minutes the first time)");
        let done = self.call(&w.name, out, clean).exec()?;
        for l in done
            .stdout
            .lines()
            .filter(|l| l.starts_with("Sketch uses") || l.starts_with("Global variables use"))
        {
            say.line(l.trim_end());
        }
        let image = Image::read(&out.join("out"), &w.name)?;
        let cfg = out.join("out/sdkconfig");
        let text = io("read", &cfg, fs::read_to_string(&cfg))?;
        let info = BuildInfo {
            name: w.name.clone(),
            board: w.build.board.value.clone(),
            framework: w.build.framework.value.clone(),
            chip: sdk_value(&text, "CONFIG_IDF_TARGET").unwrap_or_default(),
            flash_size: parse_size(&image.size)
                .ok_or("fw: flash_args of the build has no flash size.")?,
            release,
            image: true,
            out: out.to_path_buf(),
        };
        info.write()?;
        Ok(info)
    }
}
