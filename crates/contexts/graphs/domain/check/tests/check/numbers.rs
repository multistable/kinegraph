// SPDX-License-Identifier: Apache-2.0
//! A number is taken as the double nearest to it (types §2.6), and one that no finite double holds is refused where it is written (document §7); a retry's `first_seconds` and `factor` are at most 2^53 − 1, the most of a published number not held in 32 bits (types §2.6).

use graphs::Rule;
use kinegraph_check::parse;
use serde_json::{Value, json};

use crate::document::found;
use crate::lock::{refused_with, taken_with};
use crate::parsing::{finding, refused};

/// Returns the value that `text` holds.
fn parsed(text: &str) -> Value {
    parse(text, None).unwrap().value().clone()
}

/// A number is the double nearest to it, so numbers written otherwise that one double holds are one value.
///
/// Scenario: `1` and `1.0`; 2^53 and 2^53 + 1; `-0` and `0`; `0.1` and `1e300`, which a double of 32 bits does not hold; and `1e-400` are parsed.
///
/// Expected behavior:
/// - `1` and `1.0` are one value;
/// - 2^53 + 1 is 2^53, the double nearest to it;
/// - `-0` is equal to `0`;
/// - `0.1` and `1e300` are each the double of 64 bits nearest to it;
/// - `1e-400` is 0, the double nearest to it;
/// - none is refused.
#[test]
fn a_number_is_the_double_nearest_to_it() {
    assert_eq!(parsed("1"), parsed("1.0"));
    assert_eq!(parsed("9007199254740993"), json!(9_007_199_254_740_992_u64));
    assert_eq!(parsed("-0"), parsed("0"));
    assert_eq!(parsed("0.1"), json!(0.1));
    assert_eq!(parsed("1e300"), json!(1e300));
    assert_eq!(parsed("1e-400"), json!(0));
}

/// A number with no fraction whose magnitude is at most 2^53 is kept as a whole number, so that it is written with no fraction; any other is the double, written as one.
///
/// Scenario: `86400`, `86400.0`, `-3.0`, `-0`, `1.5`, 2^53 and its negative, 2^53 + 2 and `1e300`, past it, and 2^53 + 1, whose nearest double is 2^53, are parsed and written by `serde_json`.
///
/// Expected behavior:
/// - each whole number of at most 2^53 is written with no fraction: `86400` for both of the first two, `-3`, `0`, `9007199254740992`, `-9007199254740992`, and 2^53 for 2^53 + 1;
/// - `1.5` is written `1.5`, and the two past 2^53 each as a double, with a fraction or an exponent.
#[test]
fn a_whole_number_is_kept_whole() {
    let written = |text: &str| serde_json::to_string(&parsed(text)).unwrap();
    for (text, whole) in [
        ("86400", "86400"),
        ("86400.0", "86400"),
        ("-3.0", "-3"),
        ("-0", "0"),
        ("9007199254740992", "9007199254740992"),
        ("-9007199254740992", "-9007199254740992"),
        ("1.5", "1.5"),
        ("9007199254740994", "9007199254740994.0"),
        ("9007199254740993", "9007199254740992"),
        ("1e300", "1e+300"),
    ] {
        assert_eq!(written(text), whole, "{text}");
    }
}

/// A number that no finite double holds is refused where it is written, and every such number is a finding: an item at the number.
///
/// Scenario: a list of `1`, `1.4e+9999` and `-1e400`, under the key `a`, is parsed.
///
/// Expected behavior:
/// - two findings, in the order of the text: `/a/1` and `/a/2`, each at its number, each saying that no double holds it.
#[test]
fn a_number_that_no_double_holds_is_refused_where_it_is_written() {
    let text = r#"{"a": [1, 1.4e+9999, -1e400]}"#;
    assert_eq!(
        refused(text),
        [
            finding(
                "/a/1",
                1,
                11,
                Rule::OutOfBounds,
                "The number 1.4e+9999 is too large for any double to hold."
            ),
            finding(
                "/a/2",
                1,
                22,
                Rule::OutOfBounds,
                "The number -1e400 is too large for any double to hold."
            ),
        ]
    );
}

/// A member whose number no finite double holds is refused at its key, where the member is written.
///
/// Scenario: an object whose member `a` is `1e999` is parsed.
///
/// Expected behavior:
/// - one finding, at `/a`, at line 1 and column 2, where its key starts.
#[test]
fn a_member_whose_number_no_double_holds_is_refused_at_its_key() {
    let message = "The number 1e999 is too large for any double to hold.";
    assert_eq!(
        refused(r#"{"a": 1e999}"#),
        [finding("/a", 1, 2, Rule::OutOfBounds, message)]
    );
}

/// A retry's `first_seconds` and `factor` are refused past the most, 2^53 − 1, and taken at it (types §2.6).
///
/// Scenario: in a lock file, `retry`'s `first_seconds` and `factor` are each 9,007,199,254,740,992, 2^64 or `1e30`; then both are 9,007,199,254,740,991, written whole and with a zero fraction.
///
/// Expected behavior:
/// - each past the most is refused with one finding, at the field, of the rule `OutOfBounds`, which says the field's least and most;
/// - both at the most are taken.
#[test]
fn a_retry_s_first_seconds_and_factor_are_refused_past_the_most() {
    let at = "/kinds/0/retry";
    let fields = [("first_seconds", 0), ("factor", 1)];
    for value in [
        json!(9_007_199_254_740_992_u64),
        json!(18_446_744_073_709_551_616.0),
        json!(1e30),
    ] {
        for (field, least) in fields {
            let at = format!("{at}/{field}");
            let message = format!(
                "\"{field}\" is a number from {least} to 9,007,199,254,740,991, and this value is not one."
            );
            assert_eq!(
                refused_with(&at, Some(value.clone())),
                [found(&at, Rule::OutOfBounds, &message)],
                "{field} {value}"
            );
        }
    }
    for most in [
        json!(9_007_199_254_740_991_u64),
        json!(9_007_199_254_740_991.0),
    ] {
        let mosts = json!({"first_seconds": most, "factor": most});
        assert!(taken_with(at, Some(mosts)), "{most}");
    }
}
