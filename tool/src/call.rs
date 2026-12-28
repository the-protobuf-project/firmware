//! One program call that fw plans, shows or makes, and the lines fw says.

use crate::fsx::R;
use crate::run::{Done, Failed, run};
use std::path::{Path, PathBuf};

/// One call of a vendor program: what it is for, how it is spelled, where it
/// runs, and whether it touches the board (a call that does is never run by
/// `--dry-run`).
#[derive(Clone, Debug)]
pub struct Call {
    /// Why fw makes the call, in plain words (shown by `--dry-run`).
    pub why: String,
    /// The program.
    pub program: PathBuf,
    /// Its arguments.
    pub args: Vec<String>,
    /// The folder it runs in.
    pub cwd: PathBuf,
    /// Variables added to the environment.
    pub env: Vec<(String, String)>,
    /// True when the call opens the board's serial port.
    pub board: bool,
}

/// Quotes one word for display, the way a shell would need it.
fn quote(w: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c);
    if !w.is_empty() && w.chars().all(plain) {
        w.to_owned()
    } else {
        format!("'{}'", w.replace('\'', "'\\''"))
    }
}

impl Call {
    /// A call in the folder `cwd`, with no extra variables, not touching a board.
    pub fn new(why: &str, program: &Path, args: Vec<String>, cwd: &Path) -> Call {
        Call {
            why: why.to_owned(),
            program: program.to_path_buf(),
            args,
            cwd: cwd.to_path_buf(),
            env: Vec::new(),
            board: false,
        }
    }

    /// Adds the variables and returns the call.
    pub fn with_env(mut self, env: Vec<(String, String)>) -> Call {
        self.env = env;
        self
    }

    /// Marks the call as one that opens the board's port.
    pub fn on_board(mut self) -> Call {
        self.board = true;
        self
    }

    /// The call as one line of text, program first.
    pub fn show(&self) -> String {
        let mut words = vec![quote(&self.program.display().to_string())];
        words.extend(self.args.iter().map(|a| quote(a)));
        words.join(" ")
    }

    /// Runs the call. A failure is an error that names `why` and says what the program said.
    pub fn exec(&self) -> R<Done> {
        self.exec_or_how().map_err(|f| f.text)
    }

    /// Runs the call. A failure says how the program ended too. A call to the board shows the end of what was said, without the lines of progress.
    pub fn exec_or_how(&self) -> Result<Done, Failed> {
        let env: Vec<(&str, &str)> = self
            .env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let (why, board) = (&self.why, self.board);
        run(why, &self.program, &self.args, &self.cwd, &env, board)
    }
}

/// What fw says: each line goes to the screen and is kept, so a test can read it.
pub struct Say {
    /// Every line said so far, in order.
    pub lines: Vec<String>,
    /// True when the lines also go to the screen.
    pub live: bool,
}

impl Say {
    /// A new speaker; `live` sends the lines to the screen too.
    pub fn new(live: bool) -> Say {
        Say {
            lines: Vec::new(),
            live,
        }
    }

    /// Says a line on the output stream.
    pub fn line(&mut self, s: impl AsRef<str>) {
        if self.live {
            println!("{}", s.as_ref());
        }
        self.lines.push(s.as_ref().to_owned());
    }

    /// Says a line on the error stream (a stop, a warning).
    pub fn stop(&mut self, s: impl AsRef<str>) {
        if self.live {
            eprintln!("{}", s.as_ref());
        }
        self.lines.push(s.as_ref().to_owned());
    }

    /// Everything said, as one text.
    #[cfg(test)]
    pub fn text(&self) -> String {
        self.lines.join("\n")
    }
}
