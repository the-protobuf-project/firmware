//! Keys, scalars and flow lists of the YAML reader, on one line.

use crate::error::Error;
use crate::yaml::{Node, Pos, Scalar, Value, syntax};
use crate::yaml_list;

/// Reads a quoted string that starts at chars[0]. Returns its text and the
/// index after the closing quote. col is the column of chars[0].
pub(crate) fn quoted(
    file: &str,
    no: usize,
    col: usize,
    chars: &[char],
) -> Result<(String, usize), Error> {
    let q = chars[0];
    let mut out = String::new();
    let mut i = 1;
    while i < chars.len() {
        let c = chars[i];
        if c == q {
            if q == '\'' && chars.get(i + 1) == Some(&'\'') {
                out.push('\'');
                i += 2;
                continue;
            }
            return Ok((out, i + 1));
        }
        if q == '"' && c == '\\' {
            let esc = match chars.get(i + 1) {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('\\') => '\\',
                Some('"') => '"',
                _ => {
                    return Err(syntax(
                        file,
                        no,
                        col + i,
                        "an escape other than \\n, \\t, \\\\ and \\\" in a string.",
                    ));
                }
            };
            out.push(esc);
            i += 2;
            continue;
        }
        out.push(c);
        i += 1;
    }
    Err(syntax(
        file,
        no,
        col,
        "a string with no closing quote on the same line.",
    ))
}

/// Reads the key at the start of a line. Returns it and the index after its colon.
pub(crate) fn key(
    file: &str,
    no: usize,
    indent: usize,
    chars: &[char],
) -> Result<(String, usize), Error> {
    let col = indent + 1;
    let (text, end) = if matches!(chars[0], '"' | '\'') {
        let (t, e) = quoted(file, no, col, chars)?;
        if chars.get(e) != Some(&':') {
            return Err(syntax(file, no, col + e, "expected `:` after the key."));
        }
        (t, e)
    } else {
        let mut e = 0;
        while e < chars.len() && !(chars[e] == ':' && chars.get(e + 1).is_none_or(|c| *c == ' ')) {
            if !(chars[e].is_alphanumeric() || matches!(chars[e], '_' | '-' | '.')) {
                return Err(syntax(
                    file,
                    no,
                    col + e,
                    "a character that a key cannot hold. A line must read `key: value`.",
                ));
            }
            e += 1;
        }
        if e == chars.len() || e == 0 {
            return Err(syntax(file, no, col, "expected `key: value`."));
        }
        (chars[..e].iter().collect(), e)
    };
    Ok((text, end + 1))
}

/// Builds a scalar node.
pub(crate) fn scalar(no: usize, col: usize, text: String, quoted: bool) -> Node {
    Node {
        pos: Pos { line: no, col },
        value: Value::Scalar(Scalar { text, quoted }),
    }
}

/// Reads the value on the rest of a key line. col is the column of chars[0].
pub(crate) fn value(file: &str, no: usize, col: usize, chars: &[char]) -> Result<Node, Error> {
    let why = match chars[0] {
        '&' => "an anchor. Anchors are not allowed.",
        '*' => "an alias. Aliases are not allowed.",
        '!' => "a tag. Tags are not allowed.",
        '|' | '>' => "a block scalar. Write the value on the key's line.",
        '{' => "a map in braces. Write the keys one below another.",
        '?' | '@' | '`' => "a character that starts no value here. Put the value in quotes.",
        '[' => return yaml_list::list(file, no, col, chars),
        '"' | '\'' => {
            let (text, end) = quoted(file, no, col, chars)?;
            if end < chars.len() {
                return Err(syntax(file, no, col + end, "text after the closing quote."));
            }
            return Ok(scalar(no, col, text, true));
        }
        _ => "",
    };
    if !why.is_empty() {
        return Err(syntax(file, no, col, why));
    }
    let text: String = chars.iter().collect();
    if let Some(at) = text
        .find(": ")
        .or_else(|| text.ends_with(':').then(|| text.len() - 1))
    {
        let at = text[..at].chars().count();
        return Err(syntax(
            file,
            no,
            col + at,
            "a `:` inside a value. Put the value in quotes.",
        ));
    }
    Ok(scalar(no, col, text, false))
}
