//! The ini files of config/, read strictly: a section, `key = value` lines and
//! comments, each with its line. PlatformIO reads the same files with Python's
//! configparser, so what the two would read differently is refused here.

use crate::error::{Error, Loc};
use crate::model::At;

/// One section and its keys, in the order of the file.
pub struct Section {
    /// The name between the brackets.
    pub name: At<String>,
    /// The keys and their values.
    pub entries: Vec<(At<String>, At<String>)>,
}

/// The text before a comment: `;` or `#` at the start or after a space.
fn code(line: &str) -> &str {
    let mut before = ' ';
    for (i, c) in line.char_indices() {
        if (c == ';' || c == '#') && before.is_whitespace() {
            return &line[..i];
        }
        before = c;
    }
    line
}

/// Reads the text of a file. file names it in the messages.
pub fn parse(file: &str, text: &str) -> Result<Vec<Section>, Error> {
    let mut out: Vec<Section> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let at = Loc {
            file: file.into(),
            line: i + 1,
            col: 0,
        };
        let line = code(raw).trim_end();
        let fail = |why: &str| {
            Err(Error::Syntax {
                at: at.clone(),
                why: why.into(),
            })
        };
        let here = |s: &str| At {
            value: s.trim().to_owned(),
            at: at.clone(),
        };
        if line.trim().is_empty() {
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            return fail(
                "a line of an ini file starts at its left edge: a section, a key or a comment. A space in front would make it part of the line above.",
            );
        }
        if let Some(rest) = line.strip_prefix('[') {
            let Some(name) = rest.strip_suffix(']') else {
                return fail("the section has no closing bracket. Write it as [usb].");
            };
            if out.iter().any(|s| s.name.value == name.trim()) {
                return fail("this section is in the file twice. Put its keys together.");
            }
            out.push(Section {
                name: here(name),
                entries: Vec::new(),
            });
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return fail("this is no `key = value`, no [section] and no comment (; or #).");
        };
        let Some(section) = out.last_mut() else {
            return fail("a key comes after a section. Write the section first, such as [usb].");
        };
        if section.entries.iter().any(|(k, _)| k.value == key.trim()) {
            return fail("this key is in the section twice.");
        }
        section.entries.push((here(key), here(value)));
    }
    Ok(out)
}
