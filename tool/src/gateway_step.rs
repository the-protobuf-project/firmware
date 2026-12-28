//! The last step of generation, for a project whose firmware.yaml says `gateway: true`: gen/gateway, a Rust program that is complete but for the crates it names.
//! kiln and protoc-gen-service write the server, protoc-gen-firmware has written the table and the handlers, and the rest is tool/template/gateway/.

use crate::fsx::{R, io};
use crate::run::run;
use crate::stage::Job;
use crate::template::{MARK, fill};
use std::fs;
use std::path::Path;

/// The commit of runtime-rs that the gateway is built with. Cargo.lock names it too, so the two change together.
const REV: &str = "7760d3fd1039ee959bb4fbd4bc7d0824a8b5e6c1";

/// The versions of every crate, without the gateway's own entry.
const LOCK: &str = include_str!("../template/gateway/Cargo.lock");

/// The crates that the gateway itself names, as Cargo.lock lists them.
const CRATES: [&str; 11] = [
    "prost",
    "prost-reflect",
    "prost-types",
    "serde",
    "tokio",
    "tonic",
    "tonic-prost",
    "tonic-prost-build",
    "tpp-config",
    "tpp-grpc",
    "tpp-link-host",
];

/// Cargo.lock with the entry of this gateway in its place: cargo keeps the entries sorted, and refuses a file that it would write differently.
pub fn lock(name: &str) -> String {
    let own = format!("{name}_gateway");
    let named = |entry: &str| {
        let after = entry.split_once("name = \"").map_or("", |(_, rest)| rest);
        after.split('"').next().unwrap_or_default().to_owned()
    };
    let needs: String = CRATES.iter().map(|c| format!(" \"{c}\",\n")).collect();
    let entry =
        format!("[[package]]\nname = \"{own}\"\nversion = \"0.1.0\"\ndependencies = [\n{needs}]");
    let mut entries: Vec<&str> = LOCK.trim_end().split("\n\n").collect();
    let is_after = |e: &&str| e.starts_with("[[package]]") && named(e) > own;
    let at = entries.iter().position(is_after).unwrap_or(entries.len());
    entries.insert(at, &entry);
    entries.join("\n\n") + "\n"
}

/// The files that are the same for every project but for its name: the path below gen/gateway, and the text.
pub fn files(name: &str) -> Vec<(&'static str, String)> {
    let words = [
        ("MARK", MARK.to_owned()),
        ("NAME", name.to_owned()),
        ("UPPER", name.to_uppercase()),
        ("REV", REV.to_owned()),
    ];
    let text = |t: &str| fill(t, &words);
    vec![
        (
            "Cargo.toml",
            text(include_str!("../template/gateway/Cargo.toml")),
        ),
        ("Cargo.lock", lock(name)),
        (
            "build.rs",
            text(include_str!("../template/gateway/build.rs")),
        ),
        (
            "rustfmt.toml",
            text(include_str!("../template/gateway/rustfmt.toml")),
        ),
        (
            "src/main.rs",
            text(include_str!("../template/gateway/main.rs")),
        ),
        (
            "src/bridge.rs",
            text(include_str!("../template/gateway/bridge.rs")),
        ),
        (
            "src/streams.rs",
            text(include_str!("../template/gateway/streams.rs")),
        ),
        (
            "src/local.toml",
            text(include_str!("../template/gateway/local.toml")),
        ),
    ]
}

impl Job<'_> {
    /// Writes gen/gateway into the staging folder.
    pub(crate) fn gateway(&self) -> R<()> {
        let to = self.stage.join("gen/gateway");
        io(
            "make the folder",
            &to.join("src"),
            fs::create_dir_all(to.join("src")),
        )?;
        for (path, text) in files(self.name) {
            io("write", &to.join(path), fs::write(to.join(path), text))?;
        }
        let plugin = self.t("protoc-gen-service")?;
        let s = |p: &Path| p.display().to_string();
        let args = [
            format!("--emit=descriptors={}", s(&to.join("descriptor.bin"))),
            format!("--emit=service={}", s(&to.join("src/service"))),
            "-Cservice.lang=rust".into(),
            format!("-Cservice.app={}", self.name),
            "-I.".into(),
            format!("-I{}", s(&self.stage.join("gen/protos"))),
            self.proto_rel()?,
        ];
        // kiln finds a plugin on the PATH, so the folder of the one that fw found goes first.
        let mut path = plugin.parent().map(s).unwrap_or_default();
        if let Ok(old) = std::env::var("PATH") {
            path = format!("{path}:{old}");
        }
        let cwd = self.project.join("proto");
        let env = [("PATH", path.as_str())];
        run(
            "kiln with protoc-gen-service",
            &self.t("kiln")?,
            &args,
            &cwd,
            &env,
            false,
        )
        .map(drop)
        .map_err(|f| f.text)
    }
}
