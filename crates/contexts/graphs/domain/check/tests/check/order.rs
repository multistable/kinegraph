// SPDX-License-Identifier: Apache-2.0
//! Findings stand in the order of the text, and of two at one key, the key's before its number's.

use graphs::Rule;

use crate::parsing::{finding, refused};

/// The sentence of a finding of `1e999`.
const NUMBER: &str = "The number 1e999 is too large for any double to hold.";

/// Findings stand in the order of the text.
///
/// Scenario: an object whose member `b`, at column 10 of line 1, is a number that no double holds, and whose member `a`, on line 2, holds a list whose one item, at column 7, is another.
///
/// Expected behavior:
/// - two findings: `/b` at line 1, though its column is the greater; then `/a/0` at line 2, column 7.
#[test]
fn findings_stand_in_the_order_of_the_text() {
    let text = "{\"x\": 1, \"b\": 1e999,\n\"a\": [1e999]}";
    assert_eq!(
        refused(text),
        [
            finding("/b", 1, 10, Rule::OutOfBounds, NUMBER),
            finding("/a/0", 2, 7, Rule::OutOfBounds, NUMBER)
        ]
    );
}

/// Of two findings at one key, the key's stands before its number's.
///
/// Scenario: an object names `a` twice, the second time with a number that no double holds, so that two findings stand at the second `"a"`.
///
/// Expected behavior:
/// - two findings, both at line 1, column 10: `/a` named a second time, then `/a`'s number.
#[test]
fn of_two_findings_at_one_key_the_key_s_stands_first() {
    let again =
        "The key \"a\" is named a second time in this object, and an object names each key once.";
    assert_eq!(
        refused("{\"a\": 1, \"a\": 1e999}"),
        [
            finding("/a", 1, 10, Rule::StatedTwice, again),
            finding("/a", 1, 10, Rule::OutOfBounds, NUMBER)
        ]
    );
}
