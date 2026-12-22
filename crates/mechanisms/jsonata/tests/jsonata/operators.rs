// SPDX-License-Identifier: Apache-2.0
//! An expression writes neither `??` nor `?:`, wherever it stands in the tree, and a condition in parentheses says what either would.

use kinegraph_jsonata::{Expression, Refusal};

use crate::BOUNDS;

/// Returns the refusal of an expression that writes `operator`.
fn writes(operator: &str) -> Refusal {
    Refusal::WritesOperator {
        operator: operator.to_owned(),
    }
}

/// An expression that writes `??` or `?:` is refused, wherever it writes it, with the operator that it writes: in each place of the tree that holds another.
///
/// Scenario: `a ?? b` and `a ?: b`, alone, and in each place that a tree holds another, in the order of the texts: an item of a built list and of a list in a path; an argument of a call of a built-in function; the right side of `or` and the left side of `~>`; between a step's brackets; a step in parentheses; a condition's condition, its part if so and its part else; a key and a value of a built object; a grouping's input, its key and its value; a sort's input and its term; a transform's location, its update and what it deletes; a template's slot; an expression of a block; the operand of `-`; what a call calls, and an argument of that call. A function's body is not among them: no text reaches it, since a function is refused before what it holds.
///
/// Expected behavior:
/// - each is refused as one that writes its operator.
#[test]
fn an_expression_that_writes_either_operator_is_refused() {
    for operator in ["??", "?:"] {
        for text in [
            format!("a {operator} b"),
            format!("[1, a {operator} b]"),
            format!("a.[b {operator} c]"),
            format!("$string(a {operator} b)"),
            format!("c or (a {operator} b)"),
            format!("(a {operator} b) ~> $f()"),
            format!("a[b {operator} c]"),
            format!("a.(b {operator} c)"),
            format!("(a {operator} b) ? c : d"),
            format!("x ? a {operator} b : c"),
            format!("x ? y : (a {operator} b)"),
            format!("{{a {operator} b: 1}}"),
            format!("{{\"k\": a {operator} b}}"),
            format!("(a {operator} b){{\"k\": 1}}"),
            format!("a{{b {operator} c: 1}}"),
            format!("a{{\"k\": b {operator} c}}"),
            format!("(a {operator} b)^(c)"),
            format!("a^(b {operator} c)"),
            format!("|a {operator} b|{{}}|"),
            format!("|a|{{\"k\": b {operator} c}}|"),
            format!("|a|{{}}, b {operator} c|"),
            format!("«x{{a {operator} b}}x»"),
            format!("(1; a {operator} b)"),
            format!("-(a {operator} b)"),
            format!("(a {operator} b)(c)"),
            format!("$f(a)(b {operator} c)"),
        ] {
            assert_eq!(
                Expression::parse(&text, BOUNDS).err(),
                Some(writes(operator)),
                "{text}"
            );
        }
    }
}

/// A condition in parentheses that says what either operator would is parsed, alone or as an operand: without them, a condition binds more loosely than either operator.
///
/// Scenario: `($exists(a) ? a : b)`, for `a ?? b`; `(a ? a : b)`, for `a ?: b`; and `a or ($exists(b) ? b : c)`, for `a or b ?? c`.
///
/// Expected behavior:
/// - each is parsed.
#[test]
fn a_condition_in_parentheses_is_parsed_alone_or_as_an_operand() {
    for text in [
        "($exists(a) ? a : b)",
        "(a ? a : b)",
        "a or ($exists(b) ? b : c)",
    ] {
        assert_eq!(Expression::parse(text, BOUNDS).err(), None, "{text}");
    }
}

/// Where the marks of either operator stand as no operator, the expression is parsed.
///
/// Scenario: `??` in a text, in a template's text and in a comment; `?:` in a name in backticks and in a regular expression.
///
/// Expected behavior:
/// - each is parsed.
#[test]
fn a_mark_that_is_no_operator_is_parsed() {
    for text in [
        "\"a ?? b\"",
        "`a ?: b`",
        "«a ?? b»",
        "a /* ?? */",
        "$match(a, /(?:b)+/)",
    ] {
        assert_eq!(Expression::parse(text, BOUNDS).err(), None, "{text}");
    }
}
