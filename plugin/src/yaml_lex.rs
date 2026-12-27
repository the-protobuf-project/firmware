//! The first pass of the YAML reader: splits the text into lines with content,
//! cuts comments, and refuses tabs, document markers, block lists and
//! directives.

use crate::error::Error;
use crate::yaml::syntax;

/// One line with content: its number, its indent, and the text after the
/// indent with the comment and the trailing spaces removed.
pub(crate) struct Line {
    /// The line number, from 1.
    pub no: usize,
    /// The number of spaces before the content.
    pub indent: usize,
    /// The content.
    pub chars: Vec<char>,
}

/// Returns where the content of a line ends: before its comment. A quote
/// opens a string only at the start of a value, so "don't" is plain text.
fn content_end(file: &str, no: usize, chars: &[char]) -> Result<usize, Error> {
    let (mut quote, mut prev, mut i) = (None, '\0', 0);
    while i < chars.len() {
        let c = chars[i];
        match quote {
            Some(q) => {
                if q == '"' && c == '\\' {
                    i += 1;
                } else if c == q {
                    quote = None;
                }
            }
            None if c == '\t' => {
                return Err(syntax(
                    file,
                    no,
                    i + 1,
                    "a tab character. Indent and space with spaces only.",
                ));
            }
            None if c == '#' && (i == 0 || chars[i - 1] == ' ') => return Ok(i),
            None if (c == '"' || c == '\'') && matches!(prev, '\0' | ':' | '[' | ',') => {
                quote = Some(c)
            }
            None => {}
        }
        if c != ' ' {
            prev = c;
        }
        i += 1;
    }
    Ok(chars.len())
}

/// Splits the text into lines with content, and refuses what no line may start with.
pub(crate) fn lex(file: &str, text: &str) -> Result<Vec<Line>, Error> {
    let mut out = Vec::new();
    for (i, raw) in text.split('\n').enumerate() {
        let no = i + 1;
        let chars: Vec<char> = raw.strip_suffix('\r').unwrap_or(raw).chars().collect();
        if chars.first() == Some(&'\u{feff}') {
            return Err(syntax(
                file,
                no,
                1,
                "a byte order mark. Save the file as plain UTF-8.",
            ));
        }
        let indent = chars.iter().take_while(|c| **c == ' ').count();
        let mut end = content_end(file, no, &chars)?;
        while end > indent && chars[end - 1] == ' ' {
            end -= 1;
        }
        if end <= indent {
            continue;
        }
        let body = &chars[indent..end];
        let word: String = body.iter().take(3).collect();
        let why = match () {
            () if indent == 0 && (word == "---" || word == "...") => {
                "a document marker. Only one document is allowed."
            }
            () if body[0] == '-' && body.get(1).is_none_or(|c| *c == ' ') => {
                "a block list. Write the list on one line: [a, b]."
            }
            () if body[0] == '%' => "a directive. Directives are not allowed.",
            () => "",
        };
        if !why.is_empty() {
            return Err(syntax(file, no, indent + 1, why));
        }
        out.push(Line {
            no,
            indent,
            chars: body.to_vec(),
        });
    }
    Ok(out)
}
