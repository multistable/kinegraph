// SPDX-License-Identifier: Apache-2.0
//! A number is taken as the double nearest to it (types §2.6), and one that no finite double holds is refused where it is written (document §7).

use kinegraph_check::parse;
use serde_json::{Value, json};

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
    assert_eq!(parsed("9007199254740993"), json!(9_007_199_254_740_992.0));
    assert_eq!(parsed("-0"), parsed("0"));
    assert_eq!(parsed("0.1"), json!(0.1));
    assert_eq!(parsed("1e300"), json!(1e300));
    assert_eq!(parsed("1e-400"), json!(0.0));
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
                "The number 1.4e+9999 is too large for any double to hold."
            ),
            finding(
                "/a/2",
                1,
                22,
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
    assert_eq!(refused(r#"{"a": 1e999}"#), [finding("/a", 1, 2, message)]);
}
