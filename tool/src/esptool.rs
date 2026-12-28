//! esptool, the vendor program that reads the board. The calls fw can make are
//! the variants of `Verb`, and the one write of an Arduino image (`flash_write.rs`):
//! nothing else can be built, so no wiping and no fuse command exists in this program. The spelling follows the version
//! that is found (4.x `flash_id`, 5.x `flash-id`); it is read with `version`, never guessed.

use crate::call::Call;
use crate::find::Tools;
use crate::fsx::R;
use crate::idf_env::Idf;
use std::path::{Path, PathBuf};

/// The baud rate of the transfer of `read-flash` (the connection starts slower).
pub const READ_BAUD: u32 = 921_600;

/// The esptool commands fw may call (the allow-list of the design).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    /// Finds the chip and the size of its flash.
    FlashId,
    /// Says whether secure boot and flash encryption are on.
    GetSecurityInfo,
    /// Reads flash into a file.
    ReadFlash,
    /// Reads the chip's MAC address.
    ReadMac,
}

impl Verb {
    /// The command as esptool of this major version spells it.
    pub fn spell(self, major: u32) -> &'static str {
        let (old, new) = match self {
            Verb::FlashId => ("flash_id", "flash-id"),
            Verb::GetSecurityInfo => ("get_security_info", "get-security-info"),
            Verb::ReadFlash => ("read_flash", "read-flash"),
            Verb::ReadMac => ("read_mac", "read-mac"),
        };
        if major >= 5 { new } else { old }
    }
}

/// Reads the major version from the output of `esptool version`.
pub fn parse_major(out: &str) -> Option<u32> {
    out.split_whitespace()
        .filter_map(|t| {
            let t = t.trim_start_matches('v');
            let (major, rest) = t.split_once('.')?;
            rest.starts_with(|c: char| c.is_ascii_digit())
                .then_some(())?;
            major.parse::<u32>().ok()
        })
        .next_back()
}

/// esptool as fw runs it: a program (maybe a Python with `-m esptool`), its version, its folder.
#[derive(Clone, Debug)]
pub struct Esptool {
    program: PathBuf,
    prefix: Vec<String>,
    env: Vec<(String, String)>,
    cwd: PathBuf,
    /// The major version (4 or 5), known after `detect`.
    pub major: u32,
}

impl Esptool {
    /// Finds how to run esptool: the program found, or the IDF Python with `-m esptool`.
    pub fn locate(tools: &Tools, idf: &Idf, cwd: &Path) -> R<Esptool> {
        let (program, prefix, env) = match tools.get("esptool") {
            Some(p) => (p.to_path_buf(), Vec::new(), Vec::new()),
            None if idf.esptool_dir.is_some() => (
                idf.python.clone(),
                vec!["-m".to_owned(), "esptool".to_owned()],
                idf.env(cwd),
            ),
            None => {
                return Err("fw: esptool is missing: the vendor program that reads and checks the board. Set TPP_ESPTOOL or pass --esptool PATH, or set TPP_ESPTOOL_DIR so that `python -m esptool` works with TPP_IDF_PYTHON.".to_owned());
            }
        };
        Ok(Esptool {
            program,
            prefix,
            env,
            cwd: cwd.to_path_buf(),
            major: 0,
        })
    }

    /// esptool as a program of its own, run in the folder `cwd`.
    pub fn program(program: PathBuf, cwd: &Path) -> Esptool {
        Esptool {
            program,
            prefix: Vec::new(),
            env: Vec::new(),
            cwd: cwd.to_path_buf(),
            major: 0,
        }
    }

    /// The call that writes an image to a chip of this kind; only `flash_write.rs` spells its command and its arguments.
    pub fn image(&self, chip: &str, port: &str, rest: Vec<String>) -> Call {
        let mut args = self.prefix.clone();
        let baud = READ_BAUD.to_string();
        args.extend(["--chip", chip, "--port", port, "-b", &baud].map(str::to_owned));
        args.extend(rest);
        Call::new(
            "write the parts of the image with esptool",
            &self.program,
            args,
            &self.cwd,
        )
        .with_env(self.env.clone())
        .on_board()
    }

    /// The program, for the texts that tell a person what to type.
    pub fn program_name(&self) -> String {
        let name = self.program.display().to_string();
        if self.prefix.is_empty() {
            name
        } else {
            format!("{name} -m esptool")
        }
    }

    /// The call `version`: it does not open a port.
    pub fn version_call(&self) -> Call {
        let mut args = self.prefix.clone();
        args.push("version".to_owned());
        Call::new(
            "ask esptool its version, to spell its commands",
            &self.program,
            args,
            &self.cwd,
        )
        .with_env(self.env.clone())
    }

    /// Runs `version` and keeps the major version. Only 4.x and 5.x are known; anything else stops.
    pub fn detect(&mut self) -> R<u32> {
        let out = self.version_call().exec()?;
        let text = format!("{}\n{}", out.stdout, out.stderr);
        match parse_major(&text) {
            Some(m @ (4 | 5)) => {
                self.major = m;
                Ok(m)
            }
            Some(m) => Err(format!(
                "fw: esptool {m}.x is not known; fw spells the commands of 4.x and 5.x."
            )),
            None => Err(format!(
                "fw: cannot read the version of esptool from `{}`.",
                text.trim()
            )),
        }
    }

    /// One call of the allow-list, on this port, with these arguments after the command.
    pub fn call(&self, verb: Verb, port: &str, why: &str, rest: &[String]) -> Call {
        let mut args = self.prefix.clone();
        args.extend(["--port".to_owned(), port.to_owned()]);
        if verb == Verb::ReadFlash {
            args.extend(["-b".to_owned(), READ_BAUD.to_string()]);
        }
        args.push(verb.spell(self.major).to_owned());
        args.extend(rest.iter().cloned());
        Call::new(why, &self.program, args, &self.cwd)
            .with_env(self.env.clone())
            .on_board()
    }
}
