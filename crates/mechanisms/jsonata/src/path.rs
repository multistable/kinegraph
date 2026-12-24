// SPDX-License-Identifier: Apache-2.0
//! A path: the expression that is keys and indexes alone, as `JSONata` writes one.

use std::fmt;
use std::hash::{Hash, Hasher};

use jsonata_core::ast::{AstNode, PathStep, Stage, UnaryOp};
use number::exact_whole;
use serde_json::{Map, Value};

use crate::bounds::Bounds;
use crate::expression::Expression;
use crate::failure::Refusal;
use crate::value;

/// One step of a path.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Step {
    /// A key of an object, as it is written, without backticks.
    Key(String),
    /// An index into a list: from its start where it is 0 or more, and from its end where
    /// it is negative, so that -1 is the last item. A value that is no list is read as a
    /// list of one.
    Index(i64),
}

/// The words that `JSONata` reads as values, `true`, `false`, `null` and `undefined`, which a
/// path writes as keys only between backticks.
const VALUES: [&str; 4] = ["true", "false", "null", "undefined"];

impl fmt::Display for Step {
    /// Writes the step as a path writes it, after a `.` where it is a key: a key that is a plain
    /// name, a letter or `_` and then letters, digits and `_`, and none of the words that
    /// `JSONata` reads as values, as it is; any other between backticks, as in `` `t-1` ``; and
    /// an index between brackets, as in `[0]`. A key that holds a backtick cannot be written in
    /// a path, and is written between backticks all the same.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(key) => {
                let mut characters = key.chars();
                let plain = characters
                    .next()
                    .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
                    && characters
                        .all(|character| character.is_ascii_alphanumeric() || character == '_')
                    && !VALUES.contains(&key.as_str());
                if plain {
                    write!(formatter, "{key}")
                } else {
                    write!(formatter, "`{key}`")
                }
            }
            Self::Index(index) => write!(formatter, "[{index}]"),
        }
    }
}

/// A path: one key or more, each with indexes or none, as in `order.lines[0].sku`.
///
/// It is an [`Expression`], parsed and evaluated as `JSONata` parses and evaluates any. `$`
/// at its start names the whole of what it reads from, so `$.order.total` and
/// `order.total` are one path, and are equal.
#[derive(Debug, Clone)]
pub struct Path {
    /// What it reads, step by step.
    steps: Vec<Step>,
    /// The expression that it is.
    expression: Expression,
}

impl Path {
    /// Parses `text` as a path, held to `bounds`.
    ///
    /// # Errors
    ///
    /// Returns what [`Expression::parse`] refuses `text` for, and else
    /// [`Refusal::NoPath`] where the expression is more than keys and indexes.
    pub fn parse(text: &str, bounds: Bounds) -> Result<Self, Refusal> {
        let expression = Expression::parse(text, bounds)?;
        let steps = steps(expression.tree()).ok_or(Refusal::NoPath)?;
        Ok(Self { steps, expression })
    }

    /// Returns what the path reads: its keys and indexes, in order.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// Returns the value at the path in `data`, or `None` where it is missing. A path
    /// starts at a key, so it reads from an object, and two paths that are equal read the
    /// same value from each. A key or an index that reaches into a list is read in each of
    /// its items, so that `items.id` gives the `id` of each item, and the value itself
    /// where there is one alone.
    ///
    /// A path never fails as it is read over a value of JSON. A function and a number that
    /// is not finite are refusals of this crate's own conversion of what `jsonata-core` gives,
    /// not of `JSONata`'s evaluator, and a read of keys and indexes from JSON gives neither;
    /// nor does the evaluator stop on one. Were a failure to come, it would read as nothing,
    /// as a missing value does. So what it reads is a value or nothing.
    #[must_use]
    pub fn evaluate(&self, data: &Map<String, Value>) -> Option<Value> {
        value::evaluate(self.expression.tree(), Value::Object(data.clone()))
            .ok()
            .flatten()
    }
}

impl PartialEq for Path {
    fn eq(&self, other: &Self) -> bool {
        self.steps == other.steps
    }
}

impl Eq for Path {}

impl Hash for Path {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.steps.hash(state);
    }
}

/// Returns the steps of `tree`, or `None` where it is no path. A tree of `JSONata`'s is a
/// path of one step or more, and `$` alone is no path but a variable, so a path that is
/// kept here has a key at least.
fn steps(tree: &AstNode) -> Option<Vec<Step>> {
    let AstNode::Path { steps: written } = tree else {
        return None;
    };
    let whole = written.first().is_some_and(|first| {
        first.stages.is_empty()
            && plain(first)
            && matches!(&first.node, AstNode::Variable(name) if name.is_empty())
    });
    let mut steps = Vec::new();
    for written in written.iter().skip(usize::from(whole)) {
        let AstNode::Name(key) = &written.node else {
            return None;
        };
        if !plain(written) {
            return None;
        }
        steps.push(Step::Key(key.clone()));
        for stage in &written.stages {
            let Stage::Filter(inside) = stage else {
                return None;
            };
            steps.push(Step::Index(index(inside)?));
        }
    }
    Some(steps)
}

/// Returns whether `step` binds no name and names no ancestor, as `@`, `#` and `%` do.
pub(crate) fn plain(step: &PathStep) -> bool {
    let PathStep {
        node: _,
        stages: _,
        focus,
        index_var,
        ancestor_label,
        is_tuple,
        inner_tuple,
        id: _,
        runs_on_nothing: _,
    } = step;
    focus.is_none() && index_var.is_none() && ancestor_label.is_none() && !is_tuple && !inner_tuple
}

/// Returns the index that stands between a step's brackets, or `None` where what stands
/// there is no whole number, written alone or after `-`.
pub(crate) fn index(inside: &AstNode) -> Option<i64> {
    if let AstNode::Number(number) = inside {
        return exact_whole(*number);
    }
    let AstNode::Unary {
        op: UnaryOp::Negate,
        operand,
    } = inside
    else {
        return None;
    };
    let AstNode::Number(number) = **operand else {
        return None;
    };
    exact_whole(-number)
}
