// SPDX-License-Identifier: Apache-2.0
//! A file's text parsed into one JSON value, with where the text writes each value in it, or
//! refused with the findings of what is wrong.

use std::collections::BTreeMap;

use jsonc_parser::ast::{Object, Value as Tree};
use jsonc_parser::common::Ranged;
use jsonc_parser::{CollectOptions, ParseOptions};
use serde_json::{Map, Number, Value};

use crate::finding::{Finding, Location};
use crate::lines::Lines;
use crate::nesting;
use crate::pointer::Pointer;
use crate::syntax;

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
    written: BTreeMap<Pointer, (usize, usize)>,
    file: Option<String>,
}

impl Parsed {
    /// Returns the value that the text holds.
    #[must_use]
    pub fn value(&self) -> &Value {
        &self.value
    }

    /// Returns where the file writes the value at `at`: a member of an object at its key, and
    /// any other value where it starts. None where the text is no file's, or no value is at
    /// `at`.
    #[must_use]
    pub fn location(&self, at: &Pointer) -> Option<Location> {
        let file = self.file.as_ref()?;
        let &(line, column) = self.written.get(at)?;
        Some(Location {
            file: file.clone(),
            line,
            column,
        })
    }
}

/// Returns the one value that `text` holds, or the findings that refuse it, in the order in
/// which the text writes what each is of. `file` is the name of the file whose text it is,
/// where it is a file's.
///
/// # Errors
///
/// Returns one finding where the text nests deeper than [`crate::MOST_NESTING`], is not
/// JSON, or holds no value; else one for each number that no finite double holds, and one for
/// each key that an object names a second time.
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
    if let Some(offset) = nesting::past_bound(text) {
        return Err(refusal(offset, nesting::message()));
    }
    let tree = match jsonc_parser::parse_to_ast(text, &CollectOptions::default(), &STRICT) {
        Ok(parsed) => parsed.value,
        Err(error) => return Err(refusal(error.range().start, syntax::message(error.kind()))),
    };
    let Some(tree) = tree else {
        return Err(refusal(0, "The file holds no value.".to_owned()));
    };
    let mut walk = Walk {
        lines: Lines::new(text),
        file,
        written: BTreeMap::new(),
        findings: Vec::new(),
    };
    let start = tree.start();
    let value = walk.value(tree, &Pointer::root(), start);
    if !walk.findings.is_empty() {
        return Err(walk.findings);
    }
    Ok(Parsed {
        value,
        written: walk.written,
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

/// A walk of the parser's tree, in the order of the text, that makes its value, and its
/// findings in that order.
struct Walk<'t> {
    lines: Lines<'t>,
    file: Option<&'t str>,
    written: BTreeMap<Pointer, (usize, usize)>,
    findings: Vec<Finding>,
}

impl Walk<'_> {
    /// Returns the value of `tree`, which stands at `at` and is written from `from`: its key's
    /// start where it is a member of an object.
    fn value(&mut self, tree: Tree<'_>, at: &Pointer, from: usize) -> Value {
        let written = self.lines.at(from);
        self.written.insert(at.clone(), written);
        match tree {
            Tree::NullKeyword(_) => Value::Null,
            Tree::BooleanLit(literal) => Value::Bool(literal.value),
            Tree::StringLit(literal) => Value::String(literal.value.into_owned()),
            Tree::NumberLit(literal) => self.number(literal.value, literal.range.start, at),
            Tree::Array(list) => Value::Array(
                list.elements
                    .into_iter()
                    .enumerate()
                    .map(|(index, item)| {
                        let start = item.start();
                        self.value(item, &at.index(index), start)
                    })
                    .collect(),
            ),
            Tree::Object(object) => self.object(object, at),
        }
    }

    /// Returns a number as the double nearest to what is written; null, and a finding, where
    /// no finite double holds it.
    fn number(&mut self, written: &str, offset: usize, at: &Pointer) -> Value {
        if let Some(number) = written.parse::<f64>().ok().and_then(Number::from_f64) {
            return Value::Number(number);
        }
        self.wrong(
            offset,
            at,
            format!("The number {written} is too large for any double to hold."),
        );
        Value::Null
    }

    /// Returns an object, with a finding for each key that it names a second time.
    fn object(&mut self, object: Object<'_>, at: &Pointer) -> Value {
        let mut members = Map::new();
        for property in object.properties {
            let from = property.name.start();
            let key = property.name.into_string();
            let member = at.key(&key);
            if members.contains_key(&key) {
                let written = Value::from(key.as_str());
                let message = format!(
                    "The key {written} is named a second time in this object, and an object \
                     names each key once."
                );
                self.wrong(from, &member, message);
            }
            let value = self.value(property.value, &member, from);
            members.insert(key, value);
        }
        Value::Object(members)
    }

    /// Adds a finding of the value at `at`, written at `offset`.
    fn wrong(&mut self, offset: usize, at: &Pointer, message: String) {
        let (line, column) = self.lines.at(offset);
        self.findings.push(Finding {
            at: at.clone(),
            location: located(self.file, line, column),
            message,
        });
    }
}
