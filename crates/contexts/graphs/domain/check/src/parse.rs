// SPDX-License-Identifier: Apache-2.0
//! A file's text parsed into one JSON value, with where the text writes each value in it, or
//! refused with the findings of what is wrong.

mod lines;
mod syntax;

use std::collections::BTreeMap;

use jsonc_parser::ast::{Array, Object, Value as Tree};
use jsonc_parser::common::Ranged;
use jsonc_parser::{CollectOptions, ParseOptions};
use pointer::{Pointer, Step, array_index};
use serde_json::{Map, Number, Value};

use self::lines::Lines;
use crate::findings::{Finding, Location};
use crate::scan;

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

/// A file's text parsed: the one value that it holds, and where it writes each value in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    value: Value,
    written: Written,
    file: Option<String>,
}

/// Where a text writes one value, and each value in it, kept beside the value as a tree of
/// the same shape, so that what is kept grows as the text does.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Written {
    line: usize,
    column: usize,
    within: Within,
}

/// Where a text writes the values in one value.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Within {
    /// A value that is no list and no object holds none.
    Nothing,
    /// A list's items, in order.
    Items(Vec<Written>),
    /// An object's members, by key.
    Members(BTreeMap<String, Written>),
}

impl Parsed {
    /// Returns the value that the text holds.
    #[must_use]
    pub fn value(&self) -> &Value {
        &self.value
    }

    /// Returns where the file writes the value at `at`: a member of an object at its key, and
    /// any other value where it starts. None where the text is no file's, or no value is at
    /// `at`; an index is one as RFC 6901 writes it, with no sign and no leading 0.
    #[must_use]
    pub fn location(&self, at: &Pointer) -> Option<Location> {
        let file = self.file.as_ref()?;
        let (line, column) = self.written(at)?;
        Some(Location {
            file: file.clone(),
            line,
            column,
        })
    }

    /// Returns the line and the column at which the text writes the value at `at`, whether or
    /// not the text is a file's; none where no value is at `at`.
    pub(crate) fn written(&self, at: &Pointer) -> Option<(usize, usize)> {
        let mut written = &self.written;
        for step in at.steps() {
            written = match &written.within {
                Within::Items(items) => items.get(array_index(&step)?)?,
                Within::Members(members) => members.get(&step)?,
                Within::Nothing => return None,
            };
        }
        Some((written.line, written.column))
    }
}

/// Returns the one value that `text` holds, or the findings that refuse it, in the order of the
/// text and, of two at one key, the key's before its number's. `file` is the name of the file
/// whose text it is, where it is a file's.
///
/// # Errors
///
/// Returns one finding where the text is not JSON, or nests deeper than
/// [`nesting::DEEPEST`]: the first fault in it, which says why. Else returns one for each
/// number that no finite double holds, and one for each key that an object names a second
/// time.
pub fn parse(text: &str, file: Option<&str>) -> Result<Parsed, Vec<Finding>> {
    let mut lines = Lines::new(text);
    let mut refusal = |offset: usize, message: String| {
        let (line, column) = lines.at(offset);
        vec![Finding {
            at: Pointer::root(),
            location: located(file, line, column),
            message,
        }]
    };
    let parsed = jsonc_parser::parse_to_ast(text, &CollectOptions::default(), &STRICT)
        .map_err(|error| (error.range().start, syntax::message(error.kind())));
    // Where the pass and the parser both refuse the text, the one that stands first in it has
    // the finding, and the pass where both stand at one place, since it names the character.
    // The pass misjudges what stands inside a text only after something that the parser
    // refuses there, earlier.
    let tree = match (scan::refused(text), parsed) {
        (Some((offset, _)), Err((stopped, message))) if stopped < offset => {
            return Err(refusal(stopped, message));
        }
        (Some((offset, message)), _) => return Err(refusal(offset, message)),
        (None, Err((stopped, message))) => return Err(refusal(stopped, message)),
        (None, Ok(parsed)) => parsed.value,
    };
    let Some(tree) = tree else {
        return Err(refusal(0, "The file holds no value.".to_owned()));
    };
    let mut walk = Walk {
        lines: Lines::new(text),
        file,
        steps: Vec::new(),
        findings: Vec::new(),
    };
    let start = tree.start();
    let (value, written) = walk.value(tree, start);
    if !walk.findings.is_empty() {
        return Err(walk.findings);
    }
    Ok(Parsed {
        value,
        written,
        file: file.map(str::to_owned),
    })
}

/// Returns where a file writes something, where the text is a file's.
fn located(file: Option<&str>, line: usize, column: usize) -> Option<Location> {
    file.map(|file| Location {
        file: file.to_owned(),
        line,
        column,
    })
}

/// A walk of the parser's tree, in the order of the text, that makes its value and where each
/// value in it is written. It keeps the steps down to the value that it is at, and makes a
/// pointer of them only for a finding. Its findings stand in the order of the text, and of two
/// at one key, the key's before its number's.
struct Walk<'t> {
    lines: Lines<'t>,
    file: Option<&'t str>,
    steps: Vec<Step>,
    findings: Vec<Finding>,
}

impl Walk<'_> {
    /// Returns the value of `tree`, and where it and each value in it are written. It is
    /// written from `from`: its key's start where it is a member of an object.
    fn value(&mut self, tree: Tree<'_>, from: usize) -> (Value, Written) {
        let (line, column) = self.lines.at(from);
        let (value, within) = match tree {
            Tree::NullKeyword(_) => (Value::Null, Within::Nothing),
            Tree::BooleanLit(literal) => (Value::Bool(literal.value), Within::Nothing),
            Tree::StringLit(literal) => {
                (Value::String(literal.value.into_owned()), Within::Nothing)
            }
            Tree::NumberLit(literal) => (self.number(literal.value, from), Within::Nothing),
            Tree::Array(list) => self.list(list),
            Tree::Object(object) => self.object(object),
        };
        let written = Written {
            line,
            column,
            within,
        };
        (value, written)
    }

    /// Returns a number as the double nearest to what is written, kept as a whole number where
    /// it is one; null, and a finding where it is written from, where no finite double holds it.
    fn number(&mut self, written: &str, from: usize) -> Value {
        if let Some(number) = written.parse::<f64>().ok().and_then(kept) {
            return Value::Number(number);
        }
        self.wrong(
            from,
            format!("The number {written} is too large for any double to hold."),
        );
        Value::Null
    }

    /// Returns a list, and where each item is written.
    fn list(&mut self, list: Array<'_>) -> (Value, Within) {
        let mut items = Vec::with_capacity(list.elements.len());
        let mut written = Vec::with_capacity(list.elements.len());
        for (index, item) in list.elements.into_iter().enumerate() {
            let from = item.start();
            self.steps.push(Step::Index(index));
            let (value, at) = self.value(item, from);
            self.steps.pop();
            items.push(value);
            written.push(at);
        }
        (Value::Array(items), Within::Items(written))
    }

    /// Returns an object, and where each member is written, with a finding for each key that
    /// it names a second time.
    fn object(&mut self, object: Object<'_>) -> (Value, Within) {
        let mut members = Map::new();
        let mut written = BTreeMap::new();
        for property in object.properties {
            let from = property.name.start();
            let key = property.name.into_string();
            self.steps.push(Step::Key(key.clone()));
            if members.contains_key(&key) {
                let named = Value::from(key.as_str());
                let message = format!(
                    "The key {named} is named a second time in this object, and an object \
                     names each key once."
                );
                self.wrong(from, message);
            }
            let (value, at) = self.value(property.value, from);
            self.steps.pop();
            written.insert(key.clone(), at);
            members.insert(key, value);
        }
        (Value::Object(members), Within::Members(written))
    }

    /// Adds a finding of the value that the walk is at, written at `offset`.
    fn wrong(&mut self, offset: usize, message: String) {
        let (line, column) = self.lines.at(offset);
        self.findings.push(Finding {
            at: Pointer::of(&self.steps),
            location: located(self.file, line, column),
            message,
        });
    }
}

/// The largest magnitude to which every whole number is a double: 2^53 (types §2.6).
const MOST_WHOLE: f64 = 9_007_199_254_740_992.0;

/// Returns `double` as a number: a whole number where it has no fraction and its magnitude is
/// at most 2^53, so that it is written with no fraction, `-0` as `0`; else the double itself,
/// where it is finite. Either is one value with the double, as the canonical form writes it (types §2.6).
/// `jsonata`'s `value.rs` makes a double a JSON number by the same rule, in `json_number`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a double with no fraction and a magnitude of at most 2^53 is held exactly by an integer of 64 bits, of its sign"
)]
fn kept(double: f64) -> Option<Number> {
    if double.fract() != 0.0 || double.abs() > MOST_WHOLE {
        return Number::from_f64(double);
    }
    if double >= 0.0 {
        Some(Number::from(double as u64))
    } else {
        Some(Number::from(double as i64))
    }
}
