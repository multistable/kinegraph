// SPDX-License-Identifier: Apache-2.0
//! One line of a vector file read as JSON, keeping what a case's id is made from: each number as the text that the line writes, and each object's members in the order that the line holds them.
//!
//! The reading is strict: printable ASCII alone, as the export writes a line; then what JSON allows and no more, and no key twice in one object, since a reader that keeps one of the two reads another question than the line's.

use std::collections::BTreeSet;

use jsonc_parser::ast::{ObjectPropName, Value};
use jsonc_parser::{CollectOptions, ParseOptions};

/// JSON as RFC 8259 has it: every allowance of the reader is off.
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

/// A JSON value, as it is written: a case's, or an answer that a slot gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number, as its text: `1` is not `1.0`.
    Number(String),
    /// A text, its escapes read.
    Text(String),
    /// An array.
    Array(Vec<Json>),
    /// An object: its members in their order.
    Object(Vec<(String, Json)>),
}

/// Why a text holds no JSON value that a case could be.
pub(crate) enum Unread {
    /// It holds a character outside printable ASCII, at this column from 1.
    Unprintable(usize),
    /// It breaks JSON's grammar: the reader's own words, with the column.
    Grammar(String),
    /// An object holds a key twice.
    Twice(String),
    /// It holds nothing.
    Empty,
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unprintable(column) => write!(
                f,
                "column {column} holds a character outside printable ASCII"
            ),
            Self::Grammar(words) => write!(f, "it is not JSON: {words}"),
            Self::Twice(key) => write!(f, "an object holds the key `{key}` twice"),
            Self::Empty => write!(f, "it holds no JSON value"),
        }
    }
}

/// Returns the one JSON value that `text` holds.
pub(crate) fn read(text: &str) -> Result<Json, Unread> {
    if let Some(column) = text.chars().position(|each| !(' '..='~').contains(&each)) {
        return Err(Unread::Unprintable(column + 1));
    }
    // The text is one line, so the reader's line is left out: a finding names the file's own.
    let parsed =
        jsonc_parser::parse_to_ast(text, &CollectOptions::default(), &STRICT).map_err(|error| {
            Unread::Grammar(format!(
                "{} at column {}",
                error.kind(),
                error.column_display()
            ))
        })?;
    parsed.value.map_or(Err(Unread::Empty), tree)
}

/// Returns the tree of one value that the reader gave.
fn tree(value: Value<'_>) -> Result<Json, Unread> {
    Ok(match value {
        Value::NullKeyword(_) => Json::Null,
        Value::BooleanLit(literal) => Json::Bool(literal.value),
        Value::NumberLit(literal) => Json::Number(literal.value.to_owned()),
        Value::StringLit(literal) => Json::Text(literal.value.into_owned()),
        Value::Array(array) => Json::Array(
            array
                .elements
                .into_iter()
                .map(tree)
                .collect::<Result<_, _>>()?,
        ),
        Value::Object(object) => {
            let mut seen = BTreeSet::new();
            let mut members = Vec::with_capacity(object.properties.len());
            for property in object.properties {
                let key = match property.name {
                    ObjectPropName::String(literal) => literal.value.into_owned(),
                    // The strict reading takes no key that is not quoted, so this is never met.
                    ObjectPropName::Word(word) => {
                        return Err(Unread::Grammar(format!(
                            "the key `{}` is not quoted",
                            word.value
                        )));
                    }
                };
                if !seen.insert(key.clone()) {
                    return Err(Unread::Twice(key));
                }
                members.push((key, tree(property.value)?));
            }
            Json::Object(members)
        }
    })
}

impl Json {
    /// Returns the member `key` of an object; none for another value, or where it lacks the member.
    pub(crate) fn get(&self, key: &str) -> Option<&Self> {
        self.members()?
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    /// Returns the text of a text; none for another value.
    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::Array(_) | Self::Object(_) => None,
        }
    }

    /// Returns the members of an object; none for another value.
    pub(crate) fn members(&self) -> Option<&[(String, Self)]> {
        match self {
            Self::Object(members) => Some(members),
            Self::Null | Self::Bool(_) | Self::Number(_) | Self::Text(_) | Self::Array(_) => None,
        }
    }

    /// Returns what JSON writes the value as, in words: `null`, or a boolean, a number, a text, an array or an object.
    pub(crate) fn written_as(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "a boolean",
            Self::Number(_) => "a number",
            Self::Text(_) => "a text",
            Self::Array(_) => "an array",
            Self::Object(_) => "an object",
        }
    }

    /// Returns the value at `pointer`, an RFC 6901 pointer from this one; none where nothing stands there.
    pub(crate) fn at(&self, pointer: &str) -> Option<&Self> {
        steps(pointer)?
            .iter()
            .try_fold(self, |value, step| match value {
                Self::Array(items) => items.get(step.parse::<usize>().ok()?),
                Self::Object(members) => members
                    .iter()
                    .find(|(name, _)| name == step)
                    .map(|(_, item)| item),
                Self::Null | Self::Bool(_) | Self::Number(_) | Self::Text(_) => None,
            })
    }

    /// Returns the value at `pointer`, to change it; none where nothing stands there.
    pub(crate) fn at_mut(&mut self, pointer: &str) -> Option<&mut Self> {
        steps(pointer)?
            .iter()
            .try_fold(self, |value, step| match value {
                Self::Array(items) => items.get_mut(step.parse::<usize>().ok()?),
                Self::Object(members) => members
                    .iter_mut()
                    .find(|(name, _)| name == step)
                    .map(|(_, item)| item),
                Self::Null | Self::Bool(_) | Self::Number(_) | Self::Text(_) => None,
            })
    }
}

/// Returns the steps of an RFC 6901 pointer, each unescaped; none where it is no pointer.
fn steps(pointer: &str) -> Option<Vec<String>> {
    if pointer.is_empty() {
        return Some(Vec::new());
    }
    let rest = pointer.strip_prefix('/')?;
    Some(
        rest.split('/')
            .map(|step| step.replace("~1", "/").replace("~0", "~"))
            .collect(),
    )
}

/// Returns the pointer one step below `at`, the step escaped as RFC 6901 asks.
pub(crate) fn below(at: &str, step: &str) -> String {
    format!("{at}/{}", step.replace('~', "~0").replace('/', "~1"))
}
