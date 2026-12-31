// SPDX-License-Identifier: Apache-2.0
//! A value by the form in which it is written, an expression, a template and a guard (document
//! §4), as the check took each: an expression parsed as `JSONata` within its bounds (bounds §2), a
//! template taken apart, each of its slots a path parsed within the same bounds, and a predicate
//! built over paths within its own, so that what reads a graph neither looks for `$expr` or `{{`
//! nor parses a text.

use std::collections::BTreeMap;

use jsonata::Path;
use pointer::Pointer;
use predicate::Predicate;
use serde_json::{Map, Value};
use template::Part;

/// A value by the form in which it is written (document §4), as the check judged it by what its
/// position takes. Where a position takes an expression, so does each position inside a literal
/// object or list written there, and so with a template, so such an object or list is given member
/// by member, or item by item, wherever an expression or a template stands inside it; a value with
/// none inside is a literal whole.
#[derive(Debug, Clone, PartialEq)]
pub enum Formed {
    /// A literal, which gives itself: no position inside it holds an expression or a template.
    Literal(Value),
    /// An expression, which a run evaluates.
    Expression(Expression),
    /// A template, which a run prints: a text with one slot or more. A text with none is a literal.
    Template(Template),
    /// A literal object of which a position inside holds an expression or a template: each member
    /// by its form, by key.
    Object(BTreeMap<String, Formed>),
    /// A literal list of which a position inside holds an expression or a template: each item by
    /// its form.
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

/// A template (document §4): its text as written, and the parts that it was taken apart into, its
/// texts and its slots in their order, each slot the path that it holds, parsed within the bounds
/// of an expression (bounds §2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    pub(crate) text: String,
    pub(crate) parts: Vec<Part<Path>>,
}

/// A guard (document §4): an expression, which gives a run its yes or no, or a predicate over
/// paths.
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
    /// order of their keys and the items in theirs. A literal holds none, and a template is none:
    /// [`Formed::templates`] gives each.
    pub fn expressions(&self, at: &Pointer) -> impl Iterator<Item = (Pointer, &Expression)> {
        (self.undivided(at).into_iter()).filter_map(|(at, formed)| match formed {
            Self::Expression(expression) => Some((at, expression)),
            Self::Literal(_) | Self::Template(_) | Self::Object(_) | Self::List(_) => None,
        })
    }

    /// Returns each template of the value, which stands at `at`, with its position, as
    /// [`Formed::expressions`] gives each expression.
    pub fn templates(&self, at: &Pointer) -> impl Iterator<Item = (Pointer, &Template)> {
        (self.undivided(at).into_iter()).filter_map(|(at, formed)| match formed {
            Self::Template(template) => Some((at, template)),
            Self::Literal(_) | Self::Expression(_) | Self::Object(_) | Self::List(_) => None,
        })
    }

    /// Returns each value in this one, which stands at `at`, that is no object and no list by
    /// form, with its position, in the order that [`Formed::expressions`] says: this one alone
    /// where it is none itself.
    fn undivided(&self, at: &Pointer) -> Vec<(Pointer, &Self)> {
        match self {
            Self::Literal(_) | Self::Expression(_) | Self::Template(_) => vec![(at.clone(), self)],
            Self::Object(members) => (members.iter())
                .flat_map(|(key, member)| member.undivided(&at.key(key)))
                .collect(),
            Self::List(items) => (items.iter().enumerate())
                .flat_map(|(index, item)| item.undivided(&at.index(index)))
                .collect(),
        }
    }

    /// Returns the value as the document writes it, each object in which an expression or a
    /// template stands with its members in the order of their keys, as [`Formed::Object`] holds
    /// them, each expression as an object with the one key `$expr` and each template as its text.
    /// Nothing reads a value so at a run, where the machine reads one by its form: it is the
    /// inverse of forming, which this crate's tests compare a form with.
    #[must_use]
    pub fn written(&self) -> Value {
        match self {
            Self::Literal(value) => value.clone(),
            Self::Expression(expression) => {
                let mut written = Map::new();
                written.insert("$expr".to_owned(), Value::from(expression.text()));
                Value::Object(written)
            }
            Self::Template(template) => Value::from(template.text()),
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

impl Template {
    /// Returns the template's text as written, its slots in it.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the template's parts, in their order: its texts, and its slots, each the path at
    /// which a run reads the value that it prints there.
    #[must_use]
    pub fn parts(&self) -> &[Part<Path>] {
        &self.parts
    }

    /// Returns the path of each of the template's slots, in their order: what it reads.
    pub fn slots(&self) -> impl Iterator<Item = &Path> {
        self.parts.iter().filter_map(|part| match part {
            Part::Text(_) => None,
            Part::Slot(path) => Some(path),
        })
    }
}

impl PartialEq for Expression {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl Eq for Expression {}
