// SPDX-License-Identifier: Apache-2.0
//! A guard: the yes or no that a node, an edge, a message edge or a case of a choice is written with, under `when` (document §4).
//!
//! A guard is an expression, written as an object with the key `$expr`, or a predicate, an object with the key `op`. The two keys never stand together, so a guard is always one of the two. Whether an expression gives a boolean, and whether a path is one, is the check's.

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Number, Value};

/// A node's, an edge's or a case's guard (document §4).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Guard {
    /// An expression that gives a boolean, in `jsonata` or in `cel`.
    Expression(GuardExpression),
    /// A predicate.
    Predicate(Predicate),
}

/// An expression that stands as a guard. Only a guard may say `cel`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct GuardExpression {
    /// The expression's text.
    #[serde(rename = "$expr")]
    #[schemars(length(max = 8192))]
    pub expr: String,
    /// The language of the text. Left out, `jsonata`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<Lang>,
}

/// The language that a guard's expression is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    /// `jsonata`, the language of every expression.
    Jsonata,
    /// CEL, with the functions of its standard definitions alone.
    Cel,
}

/// A predicate: three operators join other predicates, and the rest test one subject, which is a path (document §4).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Predicate {
    /// Each of its conditions holds.
    And(Joined),
    /// At least one of its conditions holds.
    Or(Joined),
    /// Its condition does not hold.
    Not(Negated),
    /// The subject equals the value. A missing subject equals null alone.
    Equals(Equality),
    /// The subject does not equal the value.
    NotEquals(Equality),
    /// The subject is there, has the value's type, and is greater.
    GreaterThan(Order),
    /// The subject is there, has the value's type, and is greater or equal.
    GreaterThanOrEqual(Order),
    /// The subject is there, has the value's type, and is less.
    LessThan(Order),
    /// The subject is there, has the value's type, and is less or equal.
    LessThanOrEqual(Order),
    /// The subject is there and is one of the values.
    In(Membership),
    /// The subject is not one of the values.
    NotIn(Membership),
    /// The subject is a text that holds the value within it, a list that holds it as an item, or an object that has it as a key.
    Contains(Containment),
    /// The subject does not contain the value.
    NotContains(Containment),
    /// The subject is a text that starts with the value.
    StartsWith(Affix),
    /// The subject is a text that ends with the value.
    EndsWith(Affix),
    /// The subject is a text in which the pattern is found.
    Matches(Match),
    /// The subject is there, null or not.
    Exists(Test),
    /// The subject is not there.
    NotExists(Test),
    /// The subject is there and is null.
    IsNull(Test),
    /// The subject is there and is not null.
    IsNotNull(Test),
    /// The subject is there and is none of null, false, zero, empty text, an empty list and an empty object.
    IsTruthy(Test),
    /// The subject is not truthy.
    IsFalsy(Test),
}

/// What `and` and `or` join.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Joined {
    /// Two predicates or more.
    #[schemars(length(min = 2))]
    pub conditions: Vec<Predicate>,
}

/// What `not` turns.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Negated {
    /// One predicate.
    pub condition: Box<Predicate>,
}

/// A subject and a literal, which `equals` and `not_equals` compare.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Equality {
    /// The path that the predicate tests.
    pub subject: String,
    /// A literal.
    pub value: Value,
}

/// A subject and a number or a text, which the four comparisons order.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Order {
    /// The path that the predicate tests.
    pub subject: String,
    /// A number or a text.
    pub value: Comparand,
}

/// The value that a comparison orders the subject against.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Comparand {
    /// A number.
    Number(Number),
    /// A text.
    Text(String),
}

/// A subject and a list of literals, which `in` and `not_in` look in.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Membership {
    /// The path that the predicate tests.
    pub subject: String,
    /// A list of literals.
    pub value: Vec<Value>,
}

/// A subject and a literal, which `contains` and `not_contains` look for.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Containment {
    /// The path that the predicate tests.
    pub subject: String,
    /// A literal.
    pub value: Value,
}

/// A subject and a text, which `starts_with` and `ends_with` look for at an end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Affix {
    /// The path that the predicate tests.
    pub subject: String,
    /// A text.
    pub value: String,
}

/// A subject and a pattern, which `matches` looks for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Match {
    /// The path that the predicate tests.
    pub subject: String,
    /// A regular expression as Rust's `regex` crate reads one, which has no look-around and no back-reference.
    #[schemars(length(max = 8192))]
    pub value: String,
}

/// A subject alone, which the last six operators test.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Test {
    /// The path that the predicate tests.
    pub subject: String,
}
