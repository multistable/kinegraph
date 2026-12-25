// SPDX-License-Identifier: Apache-2.0
//! A JSON text read within `DEEPEST`: as deep as the bound, past the 127 levels that `serde_json` reads by its default, and no deeper, and one value alone.

use kinegraph_nesting::{DEEPEST, Unread, read_json};
use serde_json::{Value, json};

/// Returns lists nested `depth` levels around the number 1, as text and as the value that it writes.
fn nested(depth: usize) -> (String, Value) {
    let text = format!("{}1{}", "[".repeat(depth), "]".repeat(depth));
    let value = (0..depth).fold(json!(1), |inner, _| json!([inner]));
    (text, value)
}

/// A text that nests as deep as the bound is read as the value that it writes, and one that nests a level deeper is too deep.
///
/// Scenario: lists nested 128 levels around the number 1, one more than `serde_json` reads by its default; lists nested `DEEPEST` levels; and lists nested one level more. Each is read as a value.
///
/// Expected behavior:
/// - the texts of 128 and of `DEEPEST` levels are each read as the value that they write;
/// - the text of one level more is too deep.
#[test]
fn a_text_as_deep_as_the_bound_is_read_and_one_level_more_is_too_deep() {
    let (past_default, past_default_value) = nested(128);
    let (deepest, deepest_value) = nested(DEEPEST);
    let (deeper, _) = nested(DEEPEST + 1);

    let read = [past_default, deepest, deeper].map(|text| read_json::<Value>(text.as_bytes()));

    assert_eq!(
        read,
        [
            Ok(past_default_value),
            Ok(deepest_value),
            Err(Unread::TooDeep)
        ]
    );
}

/// A text is read where it holds one value with white space alone around it, and is not read where it holds more, is no JSON, or is no value of what is asked for.
///
/// Scenario: `  [1] `, `[1] [2]`, `[1] x` and `[1` are each read as a value; and `[1]` as a text.
///
/// Expected behavior:
/// - the first is read as the list of 1;
/// - each of the others is not read.
#[test]
fn a_text_is_read_where_it_holds_one_value_of_what_is_asked_for() {
    let read = [&b"  [1] "[..], b"[1] [2]", b"[1] x", b"[1"].map(read_json::<Value>);
    let as_text = read_json::<String>(b"[1]");

    assert_eq!(
        read,
        [
            Ok(json!([1])),
            Err(Unread::NotRead),
            Err(Unread::NotRead),
            Err(Unread::NotRead)
        ]
    );
    assert_eq!(as_text, Err(Unread::NotRead));
}
