//! The one rule for the names that firmware.yaml gives: the project, the parts, the board and framework, the settings. A name reaches generated C++, C, Swift,
//! Kotlin, plist and CMake, so it is checked where it is read, once, by the rules of all of them. Nothing from firmware.yaml is written into a generated file
//! without passing this rule or another one of the same strictness (the pin and the numbers are numbers; the find name has its own rule in read_find.rs).

use crate::error::{Error, Loc};
use crate::names_words::{C_WORDS, KEYWORDS, MACROS, OURS};

/// The most characters of a name.
pub const MAX_LEN: usize = 32;

/// What a name is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The project: lower case, because it is the namespace, the file stem and Link's table name.
    Project,
    /// A part under wiring:, which is also a member of the generated struct of the parts.
    Part,
    /// The board or the framework: the name of a folder and of a build.
    Build,
    /// The name of a setting.
    Setting,
    /// The name of a value that the device remembers: as a setting.
    Remembered,
    /// A word such as `kind`: the characters of a name, and no more.
    Word,
}

/// The rule in words, for the messages.
pub fn rule(kind: Kind) -> String {
    let chars = match kind {
        Kind::Project => "lower-case letters, digits and _",
        _ => "letters, digits, - and _",
    };
    format!(
        "a name of {chars}, starting with a letter, with no two _ in a row, at most {MAX_LEN} characters, and not a word of C, C++, Kotlin or Swift, nor a name that the generated code uses (std, tpp, app, parts, device, store, claim, ...)"
    )
}

/// Returns why the name is refused, or None. A Word has the characters of a name and nothing more.
pub fn problem(kind: Kind, name: &str) -> Option<String> {
    let first = name.chars().next()?;
    if !first.is_ascii_alphabetic() {
        return Some("it does not start with a letter".into());
    }
    if name.chars().count() > MAX_LEN {
        return Some(format!("it has {} characters", name.chars().count()));
    }
    let lower = kind == Kind::Project;
    let bad = name.chars().find(|c| {
        !(c.is_ascii_digit()
            || *c == '_'
            || (if lower {
                c.is_ascii_lowercase()
            } else {
                c.is_ascii_alphabetic() || *c == '-'
            }))
    });
    if let Some(c) = bad {
        return Some(format!("it has the character {c:?}"));
    }
    if name.contains("__") {
        return Some("two _ in a row are reserved in C and C++".into());
    }
    if kind == Kind::Word {
        return None;
    }
    let id = name.replace('-', "_");
    let field = matches!(kind, Kind::Setting | Kind::Remembered);
    if field && name.chars().any(|c| c.is_ascii_uppercase()) {
        return Some("it is written in lower case, as every field of a proto; INT32_MIN and other macros of C are not".into());
    }
    if field && MACROS.contains(&id.as_str()) {
        return Some(format!("`{id}` is a macro of the headers of C"));
    }
    if C_WORDS.contains(&id.as_str()) || KEYWORDS.contains(&id.as_str()) {
        return Some(format!("`{id}` is a word of C, C++, Kotlin or Swift"));
    }
    if OURS.contains(&id.as_str()) {
        return Some(format!("`{id}` is a name that the generated code uses"));
    }
    None
}

/// Checks a relative path of firmware.yaml (the proto file): the characters of a file name and /, no .. and no start at the root.
pub fn path_error(at: &Loc, key: &str, text: &str) -> Option<Error> {
    let ok = !text.is_empty()
        && text.len() <= 128
        && !text.starts_with('/')
        && !text.split('/').any(|s| s.is_empty() || s == "..")
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-./".contains(c));
    (!ok).then(|| Error::BadValue {
        at: at.clone(),
        path: key.into(),
        want: "a relative path of letters, digits, _, - and . with / between folders, no .. and at most 128 characters".into(),
        got: text.escape_debug().to_string(),
    })
}

/// Refuses two parts whose names become one identifier in the generated code (a-b and a_b, A and a are different, but a-b and a_b are the same).
pub fn same_identifier(parts: &[crate::model::Part]) -> Result<(), Error> {
    for (i, p) in parts.iter().enumerate() {
        let id = p.name.replace('-', "_");
        if let Some(first) = parts[..i].iter().find(|q| q.name.replace('-', "_") == id) {
            return Err(Error::BadValue {
                at: p.at.clone(),
                path: format!("wiring.{}", p.name),
                want: format!(
                    "a name that differs from `{}` (line {}) once - is written as _: both would be `{id}` in the generated code",
                    first.name, first.at.line
                ),
                got: p.name.clone(),
            });
        }
    }
    Ok(())
}

/// Makes the error of a refused name at a place, or None when the name is fine. path is the key, such as "wiring.led" or "name".
pub fn check(kind: Kind, at: &Loc, path: &str, name: &str) -> Option<Error> {
    let why = if name.is_empty() {
        Some("it is empty".to_owned())
    } else {
        problem(kind, name)
    }?;
    Some(Error::BadValue {
        at: at.clone(),
        path: path.into(),
        want: format!("{} ({why})", rule(kind)),
        got: name.escape_debug().to_string(),
    })
}
