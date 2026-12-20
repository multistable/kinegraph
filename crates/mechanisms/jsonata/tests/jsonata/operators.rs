// SPDX-License-Identifier: Apache-2.0
//! An expression writes neither `??` nor `?:`, wherever it stands in the tree, and a condition in parentheses says what either would.

use kinegraph_jsonata::{Expression, Refusal};

/// Returns the refusal of an expression that writes `operator`.
fn writes(operator: &str) -> Refusal {
    Refusal::WritesOperator {
        operator: operator.to_owned(),
    }
}

/// An expression that writes `??` or `?:` is refused, wherever it writes it, with the operator that it writes: in each place of the tree that holds another.
///
/// Scenario: `a ?? b` and `a ?: b`, alone, and in each place that a tree holds another: an item of a built list and of a list in a path, the argument of a call, a side of `or`, between a step's brackets, a step in parentheses, a part of a condition, a key and a value of a built object, a key's value of a grouping, a term of a sort, the update of a transform, the slot of a template, an expression of a block, the operand of `-`, what is called, and the left of `~>`. The body of a function is not among them: the function that holds it is refused first.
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
            format!("c or a {operator} b"),
            format!("a[b {operator} c]"),
            format!("a.(b {operator} c)"),
            format!("x ? a {operator} b : c"),
            format!("{{a {operator} b: 1}}"),
            format!("{{\"k\": a {operator} b}}"),
            format!("a{{\"k\": b {operator} c}}"),
            format!("a^(b {operator} c)"),
            format!("|a|{{\"k\": b {operator} c}}|"),
            format!("«x{{a {operator} b}}x»"),
            format!("(1; a {operator} b)"),
            format!("-(a {operator} b)"),
            format!("(a {operator} b)(c)"),
            format!("(a {operator} b) ~> $f()"),
        ] {
            assert_eq!(
                Expression::parse(&text).err(),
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
        assert_eq!(Expression::parse(text).err(), None, "{text}");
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
        assert_eq!(Expression::parse(text).err(), None, "{text}");
    }
}
