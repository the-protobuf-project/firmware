//! Reads the lines of the Arduino manifest: each word with its rule. The error
//! of a line names the file and the line.

use crate::arduino_manifest::{Copy, Library, Manifest, Root};
use crate::fsx::R;
use protoc_gen_firmware::names::{Kind, problem};

/// Checks a relative path: no `..`, no `.`, no empty part, no start at the root, no backslash.
fn relative(p: &str) -> Result<(), String> {
    let bad = p.is_empty()
        || p.contains('\\')
        || p.split('/').any(|s| s.is_empty() || s == "." || s == "..");
    if bad {
        Err(format!(
            "`{p}` must be a relative path with no `..`, such as firmware/src/runner.cpp."
        ))
    } else {
        Ok(())
    }
}

/// Reads the two fields of `copy`.
fn copy(line: usize, root: Root, from: &str, to: &str) -> Result<Copy, String> {
    let star = ["/*.cpp", "/*.c", "/*.hpp", "/*.h"]
        .iter()
        .find_map(|s| Some((from.strip_suffix(s)?, &s[3..])));
    let (from, ext) = match star {
        Some((dir, ext)) => (dir, Some(ext.to_owned())),
        None => (from, None),
    };
    relative(from)?;
    if from.contains('*') {
        return Err(format!(
            "`{from}`: a `*` stands only at the end, as /*.c, /*.cpp, /*.h or /*.hpp."
        ));
    }
    let to = match (&ext, to.strip_suffix('/')) {
        (Some(_), Some(".")) => "", // src/ itself
        (Some(_), Some(dir)) => {
            relative(dir)?;
            dir
        }
        (None, None) => {
            relative(to)?;
            to
        }
        (Some(_), None) => {
            return Err(format!(
                "`{to}` must be a folder that ends in /, because the line copies several files."
            ));
        }
        (None, Some(_)) => {
            return Err(format!(
                "`{to}` must be a file, because the line copies one file."
            ));
        }
    };
    Ok(Copy {
        line,
        root,
        from: from.to_owned(),
        ext,
        to: to.to_owned(),
    })
}

/// True for a word of letters, digits and the extra characters.
pub fn plain(s: &str, extra: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

/// Reads one line with its words into the manifest.
fn item(m: &mut Manifest, root: &mut Root, line: usize, words: &[&str]) -> Result<(), String> {
    match words {
        ["library", name] => {
            if let Some(why) = problem(Kind::Word, name) {
                return Err(format!("`{name}` is no name of a library: {why}."));
            }
            if m.libraries
                .iter()
                .any(|l| l.name.eq_ignore_ascii_case(name))
            {
                return Err(format!("the library `{name}` is there already."));
            }
            *root = Root::Runtime;
            m.libraries.push(Library {
                name: (*name).to_owned(),
                copies: Vec::new(),
            });
        }
        ["root" | "copy", ..] if m.libraries.is_empty() => {
            return Err(format!("`{}` stands before any `library` line.", words[0]));
        }
        ["root", "runtime"] => *root = Root::Runtime,
        ["root", "nanopb"] => *root = Root::Nanopb,
        ["copy", from, to] => {
            let c = copy(line, *root, from, to)?;
            if let Some(l) = m.libraries.last_mut() {
                l.copies.push(c);
            }
        }
        ["flag", f] if f.len() > 1 && f.starts_with('-') => {
            m.flags.push((*f).to_owned());
        }
        ["board", option] => {
            let (k, v) = option.split_once('=').unwrap_or((option, ""));
            if !plain(k, "_") || !plain(v, "_.-") {
                return Err(format!("`{option}` must be KEY=VALUE."));
            }
            if m.options.iter().any(|o| o.split('=').next() == Some(k)) {
                return Err(format!("the board option `{k}` is there already."));
            }
            m.options.push((*option).to_owned());
        }
        ["stack", n] => match n.parse() {
            Ok(n @ 2048..=262_144) if m.stack.is_none() => m.stack = Some(n),
            Ok(2048..=262_144) => return Err("the stack is there already.".into()),
            _ => return Err(format!("`{n}` must be a stack from 2048 to 262144 bytes.")),
        },
        [
            known @ ("library" | "root" | "copy" | "flag" | "board" | "stack"),
            ..,
        ] => {
            let form = match *known {
                "library" => "library NAME",
                "root" => "root runtime, or root nanopb",
                "copy" => "copy FROM TO",
                "flag" => "flag -TEXT (one word)",
                "board" => "board KEY=VALUE",
                _ => "stack BYTES",
            };
            return Err(format!("the line must be `{form}`."));
        }
        _ => {
            return Err(format!(
                "unknown word `{}`. The words are library, root, copy, flag, board and stack.",
                words[0]
            ));
        }
    }
    Ok(())
}

/// Reads the text of a manifest. file names it in the messages.
pub fn parse(file: &str, text: &str) -> R<Manifest> {
    let mut m = Manifest {
        file: file.to_owned(),
        ..Manifest::default()
    };
    let mut root = Root::Runtime;
    for (i, l) in text.lines().enumerate() {
        let words: Vec<&str> = l
            .split('#')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .collect();
        if !words.is_empty() {
            item(&mut m, &mut root, i + 1, &words).map_err(|why| m.error(i + 1, &why))?;
        }
    }
    Ok(m)
}
