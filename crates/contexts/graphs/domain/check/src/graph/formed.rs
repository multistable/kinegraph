// SPDX-License-Identifier: Apache-2.0
//! A value by the form in which it is written, an expression and a guard (document §4), as the
//! check took each: an expression parsed as `JSONata` within its bounds (bounds §2), and a
//! predicate built over paths within its own, so that what reads a graph neither looks for
//! `$expr` nor parses a text.

use std::collections::BTreeMap;

use jsonata::Path;
use pointer::Pointer;
use predicate::Predicate;
use serde_json::{Map, Value};

/// A value by the form in which it is written (document §4), as the check judged it by what its
/// position takes. Where a position takes an expression, so does each position inside a literal
/// object or list written there, so such an object or list is given member by member, or item by
/// item, wherever an expression stands inside it; a value with none inside is a literal whole.
#[derive(Debug, Clone, PartialEq)]
pub enum Formed {
    /// A literal, which gives itself: no position inside it holds an expression.
    Literal(Value),
    /// An expression, which a run evaluates.
    Expression(Expression),
    /// A literal object of which a position inside holds an expression: each member by its form,
    /// by key.
    Object(BTreeMap<String, Formed>),
    /// A literal list of which a position inside holds an expression: each item by its form.
    List(Vec<Formed>),
}

/// An expression: its text as written, the value of its `$expr`, and the tree that `JSONata`
/// parsed of it, which the check holds to the bounds of an expression (bounds §2) and to what an
/// expression may not write (document §4). Two expressions are equal where their texts are.
#[derive(Debug, Clone)]
pub struct Expression {
    pub(crate) text: String,
    pub(crate) parsed: jsonata::Expression,
}

/// A guard (document §4): an expression, which gives a run its yes or no, or a predicate over
/// paths. A guard in CEL is refused, since this build does not check one.
#[derive(Debug, Clone, PartialEq)]
pub enum Guard {
    /// An expression in `JSONata`.
    Expression(Expression),
    /// A predicate, whose subjects are paths.
    Predicate(Predicate<Path>),
}

impl Formed {
    /// Returns each expression of the value, which stands at `at`, with its position: the value
    /// itself where it is one, and each in an object or a list at its own, the members in the
    /// order of their keys and the items in theirs. A literal holds none.
    pub fn expressions(&self, at: &Pointer) -> impl Iterator<Item = (Pointer, &Expression)> {
        let mut expressions = Vec::new();
        self.expressions_into(at, &mut expressions);
        expressions.into_iter()
    }

    /// Puts in `expressions` each expression of the value, which stands at `at`, as
    /// [`Formed::expressions`] gives them.
    fn expressions_into<'f>(
        &'f self,
        at: &Pointer,
        expressions: &mut Vec<(Pointer, &'f Expression)>,
    ) {
        match self {
            Self::Literal(_) => {}
            Self::Expression(expression) => expressions.push((at.clone(), expression)),
            Self::Object(members) => {
                for (key, member) in members {
                    member.expressions_into(&at.key(key), expressions);
                }
            }
            Self::List(items) => {
                for (index, item) in items.iter().enumerate() {
                    item.expressions_into(&at.index(index), expressions);
                }
            }
        }
    }

    /// Returns the value as the document writes it, each object in which an expression stands
    /// with its members in the order of their keys, as [`Formed::Object`] holds them, each
    /// expression as an object with the one key `$expr`. Nothing reads a value so at a run, where
    /// the machine reads one by its form: it is the inverse of forming, which this crate's tests
    /// compare a form with.
    #[must_use]
    pub fn written(&self) -> Value {
        match self {
            Self::Literal(value) => value.clone(),
            Self::Expression(expression) => {
                let mut written = Map::new();
                written.insert("$expr".to_owned(), Value::from(expression.text()));
                Value::Object(written)
            }
            Self::Object(members) => Value::Object(
                members
                    .iter()
                    .map(|(key, member)| (key.clone(), member.written()))
                    .collect(),
            ),
            Self::List(items) => Value::Array(items.iter().map(Self::written).collect()),
        }
    }
}

impl Expression {
    /// Returns the expression's text, the value of its `$expr`, as written.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the expression as `JSONata` parsed it, within its bounds: what a run evaluates.
    #[must_use]
    pub fn parsed(&self) -> &jsonata::Expression {
        &self.parsed
    }
}

impl PartialEq for Expression {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Eq for Expression {}
