// SPDX-License-Identifier: Apache-2.0
//! Texts that nest as far as the length allows: each is refused, by the count of depth or by the parser's own limit, and none runs the stack out.

use kinegraph_jsonata::{Expression, Refusal, Unread};

use crate::BOUNDS;
use crate::texts::within;

/// Returns `inner` within as many pairs of `open` and `close` as a text of the most code points holds.
fn filled(open: &str, inner: &str, close: &str) -> String {
    let pair = open.chars().count() + close.chars().count();
    let times = (BOUNDS.characters - inner.chars().count()) / pair;
    within(open, inner, close, times)
}

/// Returns the code of `JSONata`'s parser where it is given a text nested more levels than it reads.
const PAST_THE_PARSER: &str = "U1002";

/// Returns whether `refusal` is that of a text nested too far: deep by the count, or unread by the parser, which reads no text nested more than 1,000 levels as it counts them.
fn nested_too_far(refusal: Option<Refusal>) -> bool {
    match refusal {
        Some(Refusal::Deep) => true,
        Some(Refusal::Unread(Unread { code, .. })) => code.as_deref() == Some(PAST_THE_PARSER),
        Some(
            Refusal::Long { characters: _ }
            | Refusal::WritesFunction
            | Refusal::AppliesInPart
            | Refusal::NamesFunction { name: _ }
            | Refusal::WritesOperator { operator: _ }
            | Refusal::NoPath,
        )
        | None => false,
    }
}

/// A text that nests as far as its length allows is refused, and the stack holds, whatever form nests.
///
/// Scenario: texts of up to 8,192 code points, each of one form nested as often as they hold: parentheses, lists, objects, a function's arguments, a step's brackets, the operator `-`, conditions, functions, and a chain of one operator.
///
/// Expected behavior:
/// - each is refused, as deep or as unread with the parser's code `U1002`;
/// - the check's thread is not overflowed.
#[test]
fn a_text_nested_as_far_as_its_length_allows_is_refused() {
    let texts = [
        filled("(", "1", ")"),
        filled("[", "1", "]"),
        filled("{\"k\":", "1", "}"),
        filled("$string(", "1", ")"),
        filled("a[", "0", "]"),
        filled("-", "1", ""),
        filled("a?1:", "1", ""),
        filled("function($x){", "1", "}"),
        filled("1&", "1", ""),
    ];

    for text in texts {
        assert!(text.chars().count() <= BOUNDS.characters);
        assert!(
            nested_too_far(Expression::parse(&text, BOUNDS).err()),
            "{}",
            text.get(..40).unwrap_or(&text)
        );
    }
}

/// The parser reads no text nested more than 1,000 levels as it counts them, which counts each parenthesis, each `.` and each `[`: such a text is unread, with the parser's code, though it is within the bounds of length and depth.
///
/// Scenario: `1` within 1,000 parentheses, which is 1 deep; a path of 1,001 keys, which is 1 deep; and `a` followed by `[0]` 1,000 times, which is 2 deep.
///
/// Expected behavior:
/// - each is unread, with the code `U1002`.
#[test]
fn a_text_nested_past_the_parser_s_limit_is_unread() {
    let texts = [
        within("(", "1", ")", 1_000),
        vec!["a"; 1_001].join("."),
        format!("a{}", "[0]".repeat(1_000)),
    ];

    for text in texts {
        assert!(text.chars().count() <= BOUNDS.characters);
        let Some(Refusal::Unread(Unread { code, .. })) = Expression::parse(&text, BOUNDS).err()
        else {
            panic!("{} is not unread", text.get(..40).unwrap_or(&text));
        };
        assert_eq!(code.as_deref(), Some(PAST_THE_PARSER));
    }
}
