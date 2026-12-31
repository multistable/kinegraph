// SPDX-License-Identifier: Apache-2.0
//! The file that is read: its text parsed into a tree that keeps, of each value, where it stands (its JSON Pointer, its lines and its place in the text) and, of a number, the text that writes it, which tells a count from a fraction.
//!
//! The text is JSON as RFC 8259 writes it, no object in it names a key twice, and it nests no deeper than a file may (document §7, bounds §1). A text that is none of these stops being such a file at a line and a column, which `not_converted` says (converting §5): the first of the places at which the parser, the pass over its characters and the count of its depth stop, and, where they stop at none, the first key named a second time. A number that no double holds is JSON, and the check's to refuse.

mod lines;

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use jsonc_parser::ast::Value as Tree;
use jsonc_parser::common::Ranged;
use jsonc_parser::{CollectOptions, ParseOptions, parse_to_ast};
use nesting::DEEPEST;
use pointer::Pointer;

use self::lines::Lines;

/// JSON as RFC 8259 writes it: every allowance of the parser is off.
const STRICT: ParseOptions = ParseOptions {
    allow_comments: false,
    allow_loose_object_property_names: false,
    allow_trailing_commas: false,
    allow_missing_commas: false,
    allow_single_quoted_strings: false,
    allow_hexadecimal_numbers: false,
    allow_unary_plus_numbers: false,
    allow_bare_decimal_point_numbers: false,
    allow_non_finite_numbers: false,
    allow_extended_string_escapes: false,
};

/// A value of the file that was read, with where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Old {
    /// Where it stands in the file.
    pub(crate) at: Pointer,
    /// The byte at which the text writes it: a member of an object at its key.
    pub(crate) offset: usize,
    /// The line of that byte, counted from 1.
    pub(crate) line: NonZeroU32,
    /// The line at which it ends, counted from 1.
    pub(crate) end: NonZeroU32,
    /// The value.
    pub(crate) json: Json,
}

/// A JSON value as the file writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number, as its text.
    Number(String),
    /// A text.
    Text(String),
    /// A list.
    List(Vec<Old>),
    /// An object, its members in the order of the text.
    Object(Vec<(String, Old)>),
}

/// Where a text stops being JSON that names no key twice and nests no deeper than a file may.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stop {
    /// The line, counted from 1.
    pub(crate) line: NonZeroU32,
    /// The column, counted from 1 in code points.
    pub(crate) column: NonZeroU32,
}

impl Old {
    /// Returns the text that the value is, where it is one.
    pub(crate) fn text(&self) -> Option<&str> {
        match &self.json {
            Json::Text(text) => Some(text),
            Json::Null | Json::Bool(_) | Json::Number(_) | Json::List(_) | Json::Object(_) => None,
        }
    }

    /// Returns the members of the object that the value is, where it is one.
    pub(crate) fn members(&self) -> Option<&[(String, Self)]> {
        match &self.json {
            Json::Object(members) => Some(members),
            Json::Null | Json::Bool(_) | Json::Number(_) | Json::Text(_) | Json::List(_) => None,
        }
    }

    /// Returns the items of the list that the value is, where it is one.
    pub(crate) fn items(&self) -> Option<&[Self]> {
        match &self.json {
            Json::List(items) => Some(items),
            Json::Null | Json::Bool(_) | Json::Number(_) | Json::Text(_) | Json::Object(_) => None,
        }
    }

    /// Returns the member of the value that `key` names, where the value is an object that holds it.
    pub(crate) fn member(&self, key: &str) -> Option<&Self> {
        (self.members()?.iter()).find_map(|(name, member)| (name == key).then_some(member))
    }
}

/// Returns the one value that `text` writes, with where each value in it stands.
///
/// # Errors
///
/// Where `text` stops being JSON that names no key twice and nests no deeper than a file may.
pub(crate) fn read(text: &str) -> Result<Old, Stop> {
    let lines = Lines::new(text);
    let stop = |offset: usize| {
        let (line, column) = lines.at(offset);
        Stop { line, column }
    };
    let parsed = parse_to_ast(text, &CollectOptions::default(), &STRICT);
    let parser = parsed.as_ref().err().map(|error| error.range().start);
    let deep = nesting::past(text.as_bytes(), DEEPEST);
    if let Some(first) = [parser, stray(text), deep].into_iter().flatten().min() {
        return Err(stop(first));
    }
    let Some(tree) = parsed.ok().and_then(|parsed| parsed.value) else {
        return Err(stop(0));
    };
    let start = tree.start();
    let mut walk = Walk {
        lines: &lines,
        twice: None,
    };
    let old = walk.value(tree, Pointer::root(), start);
    walk.twice.map_or(Ok(old), |offset| Err(stop(offset)))
}

/// Returns the byte offset of the first character in `text` that JSON writes nowhere, or in a text only as an escape, which the parser takes: a control character inside a text in double quotes; outside one, a control character but the tab, the line feed and the carriage return, or any character beyond ASCII.
fn stray(text: &str) -> Option<usize> {
    let (mut in_text, mut escaped) = (false, false);
    for (offset, byte) in text.bytes().enumerate() {
        if in_text {
            if byte < 0x20 {
                return Some(offset);
            }
            if escaped {
                escaped = false;
            } else {
                escaped = byte == b'\\';
                in_text = byte != b'"';
            }
        } else if byte == b'"' {
            in_text = true;
        } else if !byte.is_ascii() || (byte < 0x20 && !matches!(byte, b'\t' | b'\n' | b'\r')) {
            return Some(offset);
        }
    }
    None
}

/// A walk of the parser's tree, in the order of the text, that makes the tree of [`Old`] values, and keeps the place of the first key that an object names a second time.
struct Walk<'t> {
    /// The lines of the text.
    lines: &'t Lines<'t>,
    /// The byte at which the first key named a second time stands.
    twice: Option<usize>,
}

impl Walk<'_> {
    /// Returns the value of `tree`, which stands at `at` and is written from `from`, its key's start where it is a member of an object.
    fn value(&mut self, tree: Tree<'_>, at: Pointer, from: usize) -> Old {
        let (line, _) = self.lines.at(from);
        let (end, _) = self.lines.at(tree.end().saturating_sub(1));
        let json = match tree {
            Tree::NullKeyword(_) => Json::Null,
            Tree::BooleanLit(literal) => Json::Bool(literal.value),
            Tree::NumberLit(literal) => Json::Number(literal.value.to_owned()),
            Tree::StringLit(literal) => Json::Text(literal.value.into_owned()),
            Tree::Array(list) => {
                let items = list.elements.into_iter().enumerate();
                let items = items.map(|(index, item)| {
                    let start = item.start();
                    self.value(item, at.index(index), start)
                });
                Json::List(items.collect())
            }
            Tree::Object(object) => {
                let mut named = BTreeSet::new();
                let members = object.properties.into_iter().map(|property| {
                    let start = property.name.start();
                    let key = property.name.into_string();
                    if !named.insert(key.clone()) {
                        self.twice.get_or_insert(start);
                    }
                    let value = self.value(property.value, at.key(&key), start);
                    (key, value)
                });
                Json::Object(members.collect())
            }
        };
        Old {
            at,
            offset: from,
            line,
            end,
            json,
        }
    }
}
