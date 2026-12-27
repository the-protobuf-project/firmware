//! Flow lists of the YAML reader, [a, b], on one line.

use crate::error::Error;
use crate::yaml::{Node, Pos, Value, syntax};
use crate::yaml_scalar::{quoted, scalar};

/// Reads a flow list, [a, b], that must close on the same line.
pub(crate) fn list(file: &str, no: usize, col: usize, chars: &[char]) -> Result<Node, Error> {
    let mut items = Vec::new();
    let mut i = 1;
    loop {
        while chars.get(i) == Some(&' ') {
            i += 1;
        }
        match chars.get(i) {
            None => {
                return Err(syntax(
                    file,
                    no,
                    col,
                    "a list with no `]` on the same line.",
                ));
            }
            Some(']') if items.is_empty() => break,
            Some('[' | '{') => {
                return Err(syntax(file, no, col + i, "a list or a map inside a list."));
            }
            Some('"' | '\'') => {
                let (t, e) = quoted(file, no, col + i, &chars[i..])?;
                items.push(scalar(no, col + i, t, true));
                i += e;
            }
            Some(_) => {
                let from = i;
                while i < chars.len() && !matches!(chars[i], ',' | ']') {
                    i += 1;
                }
                let text: String = chars[from..i].iter().collect();
                let text = text.trim_end();
                if text.is_empty() || text.starts_with(['&', '*', '!', '|', '>']) {
                    return Err(syntax(
                        file,
                        no,
                        col + from,
                        "an empty or unsupported item in a list.",
                    ));
                }
                items.push(scalar(no, col + from, text.to_owned(), false));
            }
        }
        while chars.get(i) == Some(&' ') {
            i += 1;
        }
        match chars.get(i) {
            None => {
                return Err(syntax(
                    file,
                    no,
                    col,
                    "a list with no `]` on the same line.",
                ));
            }
            Some(',') => i += 1,
            Some(']') => break,
            _ => {
                return Err(syntax(
                    file,
                    no,
                    col + i.min(chars.len() - 1),
                    "expected `,` or `]` in a list.",
                ));
            }
        }
    }
    if let Some(extra) = chars.iter().skip(i + 1).position(|c| *c != ' ') {
        return Err(syntax(
            file,
            no,
            col + i + 1 + extra,
            "text after the closing `]`.",
        ));
    }
    Ok(Node {
        pos: Pos { line: no, col },
        value: Value::List(items),
    })
}
