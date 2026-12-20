// SPDX-License-Identifier: Apache-2.0
//! Texts that nest as far as the length allows: each is refused as deep, and none runs the stack out.

use kinegraph_jsonata::{Expression, MOST_CHARACTERS, Refusal};

use crate::texts::within;

/// Returns `inner` within as many pairs of `open` and `close` as a text of the most code points holds.
fn filled(open: &str, inner: &str, close: &str) -> String {
    let pair = open.chars().count() + close.chars().count();
    let times = (MOST_CHARACTERS - inner.chars().count()) / pair;
    within(open, inner, close, times)
}

/// A text that nests as far as its length allows is refused as deep, and the stack holds, whatever form nests.
///
/// Scenario: texts of up to 8,192 code points, each of one form nested as often as they hold: parentheses, lists, objects, a function's arguments, a step's brackets, the operator `-`, conditions, functions, and a chain of one operator.
///
/// Expected behavior:
/// - each is refused as deep;
/// - the test's thread is not overflowed.
#[test]
fn a_text_nested_as_far_as_its_length_allows_is_refused_as_deep() {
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
        assert!(text.chars().count() <= MOST_CHARACTERS);
        assert_eq!(
            Expression::parse(&text).err(),
            Some(Refusal::Deep),
            "{}",
            text.get(..40).unwrap_or(&text)
        );
    }
}
