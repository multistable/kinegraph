// SPDX-License-Identifier: Apache-2.0
//! An expression writes neither `??` nor `?:`: a condition says what either would.

use kinegraph_jsonata::{Expression, Refusal};

/// Returns the refusal of an expression that writes `operator`.
fn writes(operator: &str) -> Refusal {
    Refusal::WritesOperator {
        operator: operator.to_owned(),
    }
}

/// An expression that writes `??` or `?:` is refused, wherever it writes it, with the operator that it writes.
///
/// Scenario: `a ?? b` and `a ?: b`, alone, as an item of a built list, as the argument of a call, and on the right of `or`.
///
/// Expected behavior:
/// - each is refused as one that writes its operator.
#[test]
fn an_expression_that_writes_either_operator_is_refused() {
    for operator in ["??", "?:"] {
        for text in [
            format!("a {operator} b"),
            format!("[1, a {operator} b]"),
            format!("$string(a {operator} b)"),
            format!("c or a {operator} b"),
        ] {
            assert_eq!(
                Expression::parse(&text).err(),
                Some(writes(operator)),
                "{text}"
            );
        }
    }
}

/// A condition in parentheses says what either operator would, and is parsed, alone or as an operand: without them, a condition binds more loosely than either operator.
///
/// Scenario: `($exists(a) ? a : b)`, for `a ?? b`; `(a ? a : b)`, for `a ?: b`; and `a or ($exists(b) ? b : c)`, for `a or b ?? c`.
///
/// Expected behavior:
/// - each is parsed.
#[test]
fn a_condition_says_what_either_operator_would() {
    for text in [
        "($exists(a) ? a : b)",
        "(a ? a : b)",
        "a or ($exists(b) ? b : c)",
    ] {
        assert_eq!(Expression::parse(text).err(), None, "{text}");
    }
}
