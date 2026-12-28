//! Runs the programs fw drives and turns a failure into one clear message.

use crate::said::end;
use std::path::Path;
use std::process::Command;

/// What a finished program wrote.
pub struct Done {
    /// The output stream, as text.
    pub stdout: String,
    /// The error stream, as text.
    pub stderr: String,
}

/// How a program failed.
pub struct Failed {
    /// The message: what failed, the status, and what the program said.
    pub text: String,
    /// The exit code; `None` when the program was stopped from outside, or could not start.
    pub code: Option<i32>,
    /// False when the program could not start at all.
    pub started: bool,
    /// Everything it said, uncut.
    pub said: String,
}

/// Runs the command in the folder cwd with extra environment variables.
/// A program that cannot start or exits with a failure is an error that
/// names the program, its status and what it said. `short` shows only the end
/// of that, with the error stream last (for programs that count their progress).
pub fn run(
    what: &str,
    program: &Path,
    args: &[String],
    cwd: &Path,
    env: &[(&str, &str)],
    short: bool,
) -> Result<Done, Failed> {
    let out = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .envs(env.iter().copied())
        .output()
        .map_err(|e| Failed {
            text: format!("fw: cannot run {what} (`{}`): {e}", program.display()),
            code: None,
            started: false,
            said: String::new(),
        })?;
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    if out.status.success() {
        return Ok(Done { stdout, stderr });
    }
    let join = |parts: [&str; 2]| {
        let said = parts.map(str::trim_end);
        let said: Vec<&str> = said.into_iter().filter(|s| !s.is_empty()).collect();
        said.join("\n")
    };
    let shown = if short {
        join([&end(&stdout), &end(&stderr)])
    } else {
        join([&stderr, &stdout])
    };
    Err(Failed {
        text: format!("fw: {what} failed ({}).\n{shown}", out.status),
        code: out.status.code(),
        started: true,
        said: join([&stdout, &stderr]),
    })
}
