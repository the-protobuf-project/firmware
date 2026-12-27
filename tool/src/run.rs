//! Runs the programs fw drives and turns a failure into one clear message.

use std::path::Path;
use std::process::Command;

/// What a finished program wrote.
pub struct Done {
    /// The output stream, as text.
    pub stdout: String,
    /// The error stream, as text.
    pub stderr: String,
}

/// Runs the command in the folder cwd with extra environment variables.
/// A program that cannot start or exits with a failure is an error that
/// names the program, its status and what it said.
pub fn run(
    what: &str,
    program: &Path,
    args: &[String],
    cwd: &Path,
    env: &[(&str, &str)],
) -> Result<Done, String> {
    let out = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .envs(env.iter().copied())
        .output()
        .map_err(|e| format!("fw: cannot run {what} (`{}`): {e}", program.display()))?;
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if out.status.success() {
        return Ok(Done {
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr,
        });
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let said = [stderr.trim_end(), stdout.trim_end()];
    let said = said
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("\n");
    Err(format!("fw: {what} failed ({}).\n{said}", out.status))
}
