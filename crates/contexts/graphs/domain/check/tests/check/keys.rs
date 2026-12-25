// SPDX-License-Identifier: Apache-2.0
//! An object names each key once (document §7): each key named again is a finding at the key that names it again.

use graphs::{Finding, Location, Rule};
use pointer::Pointer;

use crate::parsing::{FILE, counted, finding, refused};

/// Returns the sentence of a key named a second time, `written` as JSON writes it.
fn again(written: &str) -> String {
    format!(
        "The key {written} is named a second time in this object, and an object names each key once."
    )
}

/// A key named a second time is refused at the second.
///
/// Scenario: an object that names `a`, then `b`, then `a` again, is parsed.
///
/// Expected behavior:
/// - one finding, at `/a`, at the line and column of the second `"a"`.
#[test]
fn a_key_named_a_second_time_is_refused_at_the_second() {
    let text = "{\"a\": 1,\n \"b\": 2,\n \"a\": 3}";
    assert_eq!(
        refused(text),
        [finding("/a", 3, 2, Rule::StatedTwice, &again("\"a\""))]
    );
}

/// Each key named again is a finding, at whatever depth, in the order of the text.
///
/// Scenario: an object that names `x` three times, and holds a list whose object names `y` twice before them, is parsed.
///
/// Expected behavior:
/// - three findings, in the order of the text: `/list/0/y` at its second key, then `/x` at the second and at the third.
#[test]
fn each_key_named_again_is_a_finding_in_the_order_of_the_text() {
    let text = r#"{"list": [{"y": 1, "y": 2}], "x": 1, "x": 2, "x": 3}"#;
    assert_eq!(
        refused(text),
        [
            finding("/list/0/y", 1, 20, Rule::StatedTwice, &again("\"y\"")),
            finding("/x", 1, 38, Rule::StatedTwice, &again("\"x\"")),
            finding("/x", 1, 46, Rule::StatedTwice, &again("\"x\"")),
        ]
    );
}

/// Two keys that differ only in how they are escaped are one key.
///
/// Scenario: an object that names `a`, then `\u0061`, is parsed.
///
/// Expected behavior:
/// - one finding, at `/a`, at the escaped key.
#[test]
fn keys_that_differ_only_in_escapes_are_one_key() {
    let text = r#"{"a": 1, "\u0061": 2}"#;
    assert_eq!(
        refused(text),
        [finding("/a", 1, 10, Rule::StatedTwice, &again("\"a\""))]
    );
}

/// A finding's pointer escapes the key that it names, as RFC 6901 writes it.
///
/// Scenario: an object that names the key `~/` twice is parsed.
///
/// Expected behavior:
/// - one finding, at `/~0~1`, at the second key.
#[test]
fn a_finding_s_pointer_escapes_its_key() {
    let at = Pointer::root().key("~/");
    assert_eq!(at.as_str(), "/~0~1");
    let expected = Finding {
        at,
        location: Some(Location {
            file: FILE.to_owned(),
            line: counted(1),
            column: counted(11),
        }),
        rule: Rule::StatedTwice,
        message: again("\"~/\""),
    };
    assert_eq!(refused(r#"{"~/": 1, "~/": 2}"#), [expected]);
}
