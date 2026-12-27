//! A small strict reader for the subset of YAML that firmware.yaml uses:
//! nested maps by indentation (spaces only), scalars, quoted strings, flow
//! lists such as [a, b] on one line, and comments. Anything else (tabs,
//! anchors, tags, block scalars, block lists, flow maps, several documents)
//! is an error with its line and column. The reader never guesses.

use crate::error::{Error, Loc};
use crate::yaml_lex::{Line, lex};
use crate::yaml_scalar;

/// The deepest nesting of maps that the reader accepts.
const MAX_DEPTH: usize = 16;

/// A place in the text, counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    /// The line.
    pub line: usize,
    /// The column.
    pub col: usize,
}

/// A scalar: a word, a number or a quoted string, kept as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scalar {
    /// The text, without quotes and with escapes resolved.
    pub text: String,
    /// True when the file wrote it in quotes.
    pub quoted: bool,
}

/// What a node holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// A scalar. An empty value is a scalar with empty text.
    Scalar(Scalar),
    /// A flow list, [a, b].
    List(Vec<Node>),
    /// A map, in the order of the file.
    Map(Vec<Entry>),
}

/// A value and where it starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// Where the value starts.
    pub pos: Pos,
    /// The value.
    pub value: Value,
}

/// One key of a map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The key.
    pub key: String,
    /// Where the key starts.
    pub pos: Pos,
    /// The value of the key.
    pub node: Node,
}

/// Builds a syntax error.
pub(crate) fn syntax(file: &str, line: usize, col: usize, why: &str) -> Error {
    Error::Syntax {
        at: Loc {
            file: file.into(),
            line,
            col,
        },
        why: why.into(),
    }
}

/// Reads the lines one entry at a time.
struct Parser<'a> {
    file: &'a str,
    lines: Vec<Line>,
    at: usize,
}

impl Parser<'_> {
    /// Reads the map whose keys stand at exactly indent.
    fn block(&mut self, indent: usize, depth: usize) -> Result<Node, Error> {
        let first = &self.lines[self.at];
        if depth > MAX_DEPTH {
            return Err(syntax(
                self.file,
                first.no,
                first.indent + 1,
                "nesting deeper than 16 levels.",
            ));
        }
        let pos = Pos {
            line: first.no,
            col: indent + 1,
        };
        let mut entries: Vec<Entry> = Vec::new();
        while let Some(l) = self.lines.get(self.at) {
            if l.indent < indent {
                break;
            }
            if l.indent > indent {
                return Err(syntax(
                    self.file,
                    l.no,
                    l.indent + 1,
                    "indented deeper than the key above it.",
                ));
            }
            let e = self.entry(indent, depth)?;
            if entries.iter().any(|x| x.key == e.key) {
                return Err(syntax(
                    self.file,
                    e.pos.line,
                    e.pos.col,
                    &format!("the key `{}` is written twice in this block.", e.key),
                ));
            }
            entries.push(e);
        }
        Ok(Node {
            pos,
            value: Value::Map(entries),
        })
    }

    /// Reads the key at the current line and its value, a scalar, a list or the block below.
    fn entry(&mut self, indent: usize, depth: usize) -> Result<Entry, Error> {
        let (no, chars) = (self.lines[self.at].no, self.lines[self.at].chars.clone());
        self.at += 1;
        let (key, after) = yaml_scalar::key(self.file, no, indent, &chars)?;
        let start = after + chars[after..].iter().take_while(|c| **c == ' ').count();
        let pos = Pos {
            line: no,
            col: indent + 1,
        };
        let node = if start < chars.len() {
            yaml_scalar::value(self.file, no, indent + start + 1, &chars[start..])?
        } else if let Some(next) = self.lines.get(self.at).filter(|n| n.indent > indent) {
            let inner = next.indent;
            self.block(inner, depth + 1)?
        } else {
            let value = Value::Scalar(Scalar {
                text: String::new(),
                quoted: false,
            });
            Node {
                pos: Pos {
                    line: no,
                    col: indent + after + 1,
                },
                value,
            }
        };
        Ok(Entry { key, pos, node })
    }
}

/// Reads firmware.yaml text. file names it in the errors.
pub fn parse(file: &str, text: &str) -> Result<Node, Error> {
    let lines = lex(file, text)?;
    let Some(first) = lines.first() else {
        return Err(syntax(file, 1, 1, "the file is empty."));
    };
    if first.indent != 0 {
        return Err(syntax(
            file,
            first.no,
            first.indent + 1,
            "the first key must start in column 1.",
        ));
    }
    Parser { file, lines, at: 0 }.block(0, 0)
}
