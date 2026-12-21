// SPDX-License-Identifier: Apache-2.0
//! Findings stand by line, then by column, then by message as text (types §3).

use crate::parsing::{finding, refused};

/// Findings stand by line, then by column, and two at one place by message as text.
///
/// Scenario: an object whose member `b`, at column 10 of line 1, is a number that no double holds, and which names `a` on line 2 and again at column 9, the second time with a number that no double holds, so that two findings stand at the second `"a"`.
///
/// Expected behavior:
/// - three findings: `/b` at line 1, though its column is the greater; then, at line 2 and column 9, `/a` named a second time before `/a`'s number, as "The key" stands before "The number" as text.
#[test]
fn findings_stand_by_line_then_column_then_message() {
    let text = "{\"x\": 1, \"b\": 1e999,\n\"a\": 1, \"a\": 1e999}";
    let number = "The number 1e999 is too large for any double to hold.";
    let again =
        "The key \"a\" is named a second time in this object, and an object names each key once.";
    assert_eq!(
        refused(text),
        [
            finding("/b", 1, 10, number),
            finding("/a", 2, 9, again),
            finding("/a", 2, 9, number),
        ]
    );
}
