//! What a project without a proto of its own (device_service: true, no `proto:`)
//! uses instead: the link rules and the lock of the standard service, and the
//! names of the standard messages for nanopb.

use crate::fsx::{R, io};
use crate::stage::Job;
use std::fs;
use std::path::{Path, PathBuf};

/// The standard service's proto file, below its include folder.
pub(crate) const DEVICE_PROTO: &str = "tpp/firmware/v1/device.proto";

/// The files of Google whose messages the standard protos hold.
const GOOGLE: &[&str] = &["google/protobuf/duration.proto", "google/rpc/code.proto"];

/// The link rules of a run: the paths that Link's plugin reads, and the text of the rules.
pub(crate) struct Rules {
    /// link.yaml.
    pub yaml: PathBuf,
    /// The text of link.yaml.
    pub text: String,
    /// link.lock.
    pub lock: PathBuf,
}

impl Job<'_> {
    /// True when the project has no proto of its own.
    pub(crate) fn bare(&self) -> bool {
        self.proto.is_empty()
    }

    /// The project's own proto, or none.
    pub(crate) fn own(&self) -> R<Vec<String>> {
        if self.bare() {
            Ok(Vec::new())
        } else {
            Ok(vec![self.proto_rel()?])
        }
    }

    /// The link rules: the project's link.yaml and link.lock; without a proto the
    /// standard ones, with the table named after the project.
    pub(crate) fn rules(&self) -> R<Rules> {
        if !self.bare() {
            let path = self.project.join("link.yaml");
            return Ok(Rules {
                yaml: "link.yaml".into(),
                text: io("read", &path, fs::read_to_string(&path))?,
                lock: self.project.join("link.lock"),
            });
        }
        let std = self.t("fw-proto")?;
        let from = std.join("link.yaml");
        let text = io("read", &from, fs::read_to_string(&from))?;
        // One service alone would be named after its file (device.service.hpp); the library includes Device.service.hpp, as a link with several services has it.
        let text = format!(
            "{}\ntable:\n  name: {}\nservices:\n  - match: \"tpp.firmware.v1.Device\"\n    file_stem: tpp/firmware/v1/Device\n",
            text.trim_end(),
            self.name
        );
        let yaml = self.stage.join("link.yaml");
        io("write", &yaml, fs::write(&yaml, &text))?;
        Ok(Rules {
            yaml,
            text,
            lock: std.join("link.lock"),
        })
    }

    /// Link's contract of the device: named after the link, or after the one file when the standard service is alone.
    pub(crate) fn contract(&self) -> PathBuf {
        let name = if self.bare() {
            "tpp/firmware/v1/Device.link.json"
        } else {
            "link.link.json"
        };
        self.stage.join("gen/link").join(name)
    }

    /// A path as the programs are given it: relative to the project when it is inside it.
    pub(crate) fn shown(&self, path: &Path) -> PathBuf {
        path.strip_prefix(self.project).unwrap_or(path).to_owned()
    }

    /// The protos that nanopb makes structs for: the project's, and with the device service the standard ones.
    pub(crate) fn messages(&self, std: &[String]) -> R<Vec<String>> {
        let mut files = self.own()?;
        if self.device_service {
            files.extend(std.iter().cloned());
            files.extend(GOOGLE.iter().map(|s| (*s).to_owned()));
        }
        Ok(files)
    }
}
