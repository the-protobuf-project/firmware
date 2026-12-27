//! Steps 2 and 3 of generation: Link's plugin for the device, then for the
//! host, with the lock checked (or, on request, updated).

use crate::fsx::{R, io};
use crate::host;
use crate::stage::Job;
use std::fs;
use std::path::{Path, PathBuf};

impl Job<'_> {
    /// Checks a lock the plugin wrote beside its output against the one it was given, then removes it.
    fn settle_lock(&self, written: &Path, expect: &Path) -> R<()> {
        if !written.is_file() {
            return Ok(());
        }
        let (a, b) = (
            io("read", written, fs::read(written))?,
            io("read", expect, fs::read(expect))?,
        );
        io("remove", written, fs::remove_file(written))?;
        if a == b {
            Ok(())
        } else {
            Err("fw: link.lock is not what Link's plugin computes. Run `fw generate --update-lock` after a new method, or revert the file.".into())
        }
    }

    /// Steps 2 and 3: Link's plugin for the device, then for the host.
    pub(crate) fn link(&self, std: &[String]) -> R<()> {
        let (proj, stage) = (self.project, self.stage);
        let (mode, lock_in): (_, PathBuf) = if self.update_lock {
            let input = stage.join("link.lock.in");
            let from = if proj.join("link.lock").is_file() {
                proj.join("link.lock")
            } else {
                self.t("fw-proto")?.join("link.lock")
            };
            io("copy to", &input, fs::copy(&from, &input))?;
            ("update", input)
        } else {
            if !proj.join("link.lock").is_file() {
                return Err(
                    "fw: there is no link.lock; run `fw generate --update-lock` once.".into(),
                );
            }
            ("check", PathBuf::from("link.lock"))
        };
        let yaml = io(
            "read",
            &proj.join("link.yaml"),
            fs::read_to_string(proj.join("link.yaml")),
        )?;
        if !yaml.contains("tpp.firmware.v1.Device.PublishEvent") {
            return Err("fw: link.yaml lacks the rule of the standard service (see proto/link.yaml of the firmware repository).".into());
        }
        let proto = self.proto_rel()?;
        let plugin = format!(
            "--plugin=protoc-gen-link={}",
            self.t("protoc-gen-link")?.display()
        );
        let mut files = vec![proto];
        files.extend(std.iter().cloned());
        let out = stage.join("gen/link");
        io("make the folder", &out, fs::create_dir_all(&out))?;
        let opt = format!(
            "target=cpp+nanopb+contract,config=link.yaml,lock={},lock_mode={mode},api=service,role=device",
            lock_in.display()
        );
        self.protoc(
            "Link's plugin (device)",
            vec![
                plugin.clone(),
                format!("--link_out={}", out.display()),
                format!("--link_opt={opt}"),
            ],
            &files,
        )?;
        let written = out.join("link.lock");
        let lock_out = stage.join("link.lock.out");
        if self.update_lock {
            io("copy to", &lock_out, fs::copy(&written, &lock_out))?;
        }
        let project_lock = proj.join("link.lock");
        self.settle_lock(
            &written,
            if self.update_lock {
                &lock_out
            } else {
                &project_lock
            },
        )?;
        let host_dir = stage.join("gen/test");
        io("make the folder", &host_dir, fs::create_dir_all(&host_dir))?;
        let proto_text = io(
            "read",
            &proj.join(self.proto),
            fs::read_to_string(proj.join(self.proto)),
        )?;
        let host_yaml = host_dir.join("link.host.yaml");
        io(
            "write",
            &host_yaml,
            fs::write(&host_yaml, host::host_yaml(&yaml, &proto_text, self.name)?),
        )?;
        let lock = if self.update_lock {
            lock_out.clone()
        } else {
            PathBuf::from("link.lock")
        };
        let opt = format!(
            "target=cpp,config={},lock={},lock_mode=check,api=service,role=host",
            host_yaml.display(),
            lock.display()
        );
        self.protoc(
            "Link's plugin (host)",
            vec![
                plugin,
                format!("--link_out={}", host_dir.display()),
                format!("--link_opt={opt}"),
            ],
            &files,
        )?;
        self.settle_lock(
            &host_dir.join("link.lock"),
            if self.update_lock {
                &lock_out
            } else {
                &project_lock
            },
        )
    }
}
