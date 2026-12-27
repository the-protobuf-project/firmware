//! What reading firmware.yaml needs: the file name, and the helpers that turn
//! a node into a typed value or into an error that names its place.

use crate::error::{Error, Loc};
use crate::keys;
use crate::model::At;
use crate::yaml::{self, Entry, Node, Scalar, Value};

/// The reading context: the file name and the errors it makes.
pub(crate) struct Cx<'a> {
    /// The file, as named by the parameter.
    pub file: &'a str,
}

impl Cx<'_> {
    /// Makes the place of a position.
    pub(crate) fn loc(&self, p: yaml::Pos) -> Loc {
        Loc {
            file: self.file.into(),
            line: p.line,
            col: 0,
        }
    }
    /// Makes the error for a value of the wrong kind.
    pub(crate) fn bad(&self, n: &Node, path: &str, want: &str) -> Error {
        let got = match &n.value {
            Value::Scalar(s) => s.text.clone(),
            Value::List(_) => "a list".into(),
            Value::Map(_) => "a block of keys".into(),
        };
        Error::BadValue {
            at: self.loc(n.pos),
            path: path.into(),
            want: want.into(),
            got,
        }
    }
    /// Returns the entries of a map node.
    pub(crate) fn map<'n>(&self, n: &'n Node, path: &str) -> Result<&'n [Entry], Error> {
        match &n.value {
            Value::Map(m) => Ok(m),
            _ => Err(self.bad(n, path, "a block of keys")),
        }
    }
    /// Returns the scalar of a node that holds one.
    pub(crate) fn scalar<'n>(&self, n: &'n Node, path: &str) -> Result<&'n Scalar, Error> {
        match &n.value {
            Value::Scalar(s) if !s.text.is_empty() => Ok(s),
            _ => Err(self.bad(n, path, "a single value")),
        }
    }
    /// Returns a scalar that must be one of the allowed words (any word when allowed is empty).
    pub(crate) fn word<'n>(
        &self,
        n: &'n Node,
        path: &str,
        allowed: &[&str],
    ) -> Result<&'n str, Error> {
        let s = self.scalar(n, path)?;
        if allowed.is_empty() || allowed.contains(&s.text.as_str()) {
            return Ok(&s.text);
        }
        Err(self.bad(n, path, &format!("one of {}", allowed.join(", "))))
    }
    /// Returns a true or false scalar.
    pub(crate) fn flag(&self, n: &Node, path: &str) -> Result<bool, Error> {
        Ok(self.word(n, path, &["true", "false"])? == "true")
    }
    /// Returns a whole-number scalar.
    pub(crate) fn number(&self, n: &Node, path: &str, want: &str) -> Result<i64, Error> {
        let s = self.scalar(n, path)?;
        s.text
            .parse()
            .ok()
            .filter(|_| !s.quoted)
            .ok_or_else(|| self.bad(n, path, want))
    }
    /// Returns the value of a key that must be there, or the error that asks for it.
    pub(crate) fn required<'n>(
        &self,
        map: &'n [Entry],
        at: yaml::Pos,
        path: &str,
        key: &str,
        hint: &str,
    ) -> Result<&'n Node, Error> {
        match map.iter().find(|e| e.key == key) {
            Some(e) => Ok(&e.node),
            None => Err(Error::MissingKey {
                at: self.loc(at),
                path: format!("{path}{key}"),
                hint: hint.into(),
            }),
        }
    }
    /// Pairs a value with the place of its node.
    pub(crate) fn at<T>(&self, value: T, n: &Node) -> At<T> {
        At {
            value,
            at: self.loc(n.pos),
        }
    }
}

/// Finds a key's value in a map.
pub(crate) fn find<'n>(map: &'n [Entry], key: &str) -> Option<&'n Node> {
    map.iter().find(|e| e.key == key).map(|e| &e.node)
}

/// Checks the keys of a block that the model does not keep (power, beacon, link).
pub(crate) fn plain_block(cx: &Cx, map: &[Entry], path: &str, known: &[&str]) -> Result<(), Error> {
    keys::check(cx.file, path, map, known)?;
    for e in map {
        cx.scalar(&e.node, &format!("{path}.{}", e.key))?;
    }
    Ok(())
}
