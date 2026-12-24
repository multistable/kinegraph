// SPDX-License-Identifier: Apache-2.0
//! A guard: the yes or no that a node, an edge, a message edge or a case of a choice is written with, under `when` (document §4).
//!
//! A guard is an expression, written as an object with the key `$expr`, or a predicate, an object with the key `op`. The two keys never stand together, so a guard is always one of the two. Whether an expression gives a boolean, and whether a path is one, is the check's.

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Number;

use crate::{Expression, Literal};

/// A node's, an edge's or a message edge's guard (document §4). A case's guard stands under `with`, as a value.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Guard {
    /// An expression that gives a boolean.
    Expression(Expression),
    /// A predicate.
    Predicate(Predicate),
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
    Equals(AgainstLiteral),
    /// The subject does not equal the value.
    NotEquals(AgainstLiteral),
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
    Contains(AgainstLiteral),
    /// The subject does not contain the value.
    NotContains(AgainstLiteral),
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

/// A subject and the literal it is tested against, which `equals` and `not_equals` compare, and `contains` and `not_contains` look for.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct AgainstLiteral {
    /// The path that the predicate tests.
    pub subject: String,
    /// A literal.
    pub value: Literal,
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
    pub value: Vec<Literal>,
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
    #[schemars(length(max = crate::bounds::MOST_PATTERN_CHARACTERS))]
    pub value: String,
}

/// A subject alone, which the last six operators test.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Test {
    /// The path that the predicate tests.
    pub subject: String,
}
