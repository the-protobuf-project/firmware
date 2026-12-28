//! Finds the tools. Each comes from a flag, then an environment variable, then
//! the usual places. A flag or variable that names something unusable is an
//! error: it is never skipped silently. Nothing is downloaded.

use crate::specs::{Kind, Spec, all};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Where fw looks for the usual places, and how it reads the environment.
pub struct Where<'a> {
    /// The project folder.
    pub project: &'a Path,
    /// The folder of the fw program, if known.
    pub exe_dir: Option<&'a Path>,
    /// Reads an environment variable.
    pub env: &'a dyn Fn(&str) -> Option<String>,
}

/// The tools found, by id. Optional ones may be absent.
#[derive(Debug, Default)]
pub struct Tools(BTreeMap<&'static str, PathBuf>);

impl Tools {
    /// Returns the path of a tool, if it was found.
    pub fn get(&self, id: &str) -> Option<&Path> {
        self.0.get(id).map(PathBuf::as_path)
    }

    /// Returns the path of a tool that the command needs.
    pub fn need(&self, id: &str) -> Result<&Path, String> {
        self.get(id)
            .ok_or(format!("internal: {id} was not looked for."))
    }

    /// Adds a tool, for the tests.
    pub fn insert(&mut self, id: &'static str, path: PathBuf) {
        self.0.insert(id, path);
    }
}

/// True when the path is a file that can be run.
fn is_exe(p: &Path) -> bool {
    p.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// True when the path is what the spec wants.
fn good(spec: &Spec, p: &Path) -> bool {
    match spec.kind {
        Kind::Exe => is_exe(p),
        Kind::Raw => true,
        Kind::Dir(files) => p.is_dir() && files.iter().all(|f| p.join(f).is_file()),
    }
}

/// Describes what a good path looks like, for the messages.
fn wanted(spec: &Spec) -> String {
    match spec.kind {
        Kind::Exe => "an executable file".into(),
        Kind::Raw => "text".into(),
        Kind::Dir([]) => "a folder".into(),
        Kind::Dir(f) => format!("a folder that holds {}", f.join(" and ")),
    }
}

/// Expands one usual place into the paths to try.
fn expand(usual: &str, w: &Where, nanopb: Option<&Path>) -> Vec<PathBuf> {
    if let Some(name) = usual.strip_prefix("PATH:") {
        let path = (w.env)("PATH").unwrap_or_default();
        return std::env::split_paths(&path)
            .filter(|d| !d.as_os_str().is_empty())
            .map(|d| d.join(name))
            .collect();
    }
    if let Some(rest) = usual.strip_prefix("HOME:") {
        return (w.env)("HOME")
            .filter(|h| !h.is_empty())
            .map(|h| Path::new(&h).join(rest))
            .into_iter()
            .collect();
    }
    if let Some(rest) = usual.strip_prefix("@project/") {
        return vec![w.project.join(rest)];
    }
    if let Some(rest) = usual.strip_prefix("@exe/") {
        return w.exe_dir.map(|d| d.join(rest)).into_iter().collect();
    }
    if let Some(rest) = usual.strip_prefix("@nanopb/") {
        return nanopb
            .and_then(Path::parent)
            .map(|d| d.join(rest))
            .into_iter()
            .collect();
    }
    if let Some(rest) = usual.strip_prefix("@up/") {
        let abs = std::path::absolute(w.project).unwrap_or_else(|_| w.project.to_path_buf());
        return abs
            .ancestors()
            .skip(1)
            .take(6)
            .map(|d| d.join(rest))
            .collect();
    }
    Vec::new()
}

/// Finds one tool: the flag, then the variable, then the usual places.
fn one(
    spec: &Spec,
    flag: Option<&String>,
    w: &Where,
    nanopb: Option<&Path>,
) -> Result<Option<PathBuf>, String> {
    let given = flag
        .map(|f| (format!("--{}", spec.id), f.clone()))
        .or_else(|| {
            (w.env)(spec.env)
                .filter(|v| !v.is_empty())
                .map(|v| (spec.env.to_owned(), v))
        });
    if let Some((from, v)) = given {
        let p = if spec.kind == Kind::Raw {
            PathBuf::from(&v)
        } else {
            std::path::absolute(&v).map_err(|e| format!("{from}: {e}"))?
        };
        return if good(spec, &p) {
            Ok(Some(p))
        } else {
            Err(format!(
                "{from} is `{v}`, which is not {}. It is {}.",
                wanted(spec),
                spec.what
            ))
        };
    }
    for u in spec.usual {
        for c in expand(u, w, nanopb) {
            if good(spec, &c) {
                return Ok(std::path::absolute(&c).ok());
            }
        }
    }
    if spec.optional {
        return Ok(None);
    }
    let looked = if spec.usual.is_empty() {
        String::new()
    } else {
        format!(" Usual places tried: {}.", spec.usual.join(", "))
    };
    Err(format!(
        "{} is missing: {}. Set {} or pass --{} PATH.{looked}",
        spec.id, spec.what, spec.env, spec.id
    ))
}

/// Finds the tools with these ids (and the optional ones that are there).
/// Every missing tool gets its own line in the error.
pub fn find(ids: &[&str], flags: &BTreeMap<String, String>, w: &Where) -> Result<Tools, String> {
    let mut tools = Tools::default();
    let mut errors = Vec::new();
    for s in all().filter(|s| ids.contains(&s.id)) {
        let nanopb = tools.get("nanopb-dir").map(Path::to_path_buf);
        match one(s, flags.get(s.id), w, nanopb.as_deref()) {
            Ok(Some(p)) => tools.insert(s.id, p),
            Ok(None) => {}
            Err(e) => errors.push(format!("fw: {e}")),
        }
    }
    if errors.is_empty() {
        Ok(tools)
    } else {
        Err(errors.join("\n"))
    }
}
