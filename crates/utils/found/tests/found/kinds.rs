// SPDX-License-Identifier: Apache-2.0
//! A value's kind is one of JSON's six, whatever the value holds.

use kinegraph_found::Found;
use serde_json::json;

/// Each of JSON's values is found as its kind.
///
/// Scenario: a value of each kind, two of them for each kind that holds more, is asked for its kind.
///
/// Expected behavior:
/// - null is `Null`, `true` and `false` are `Boolean`, a whole number and one with a fraction are `Number`, the empty string and another are `String`, the empty array and another are `Array`, and the empty object and another are `Object`;
/// - no value is found as `Missing`, which stands only where no value does.
#[test]
fn each_value_is_found_as_its_kind() {
    for (value, kind) in [
        (json!(null), Found::Null),
        (json!(true), Found::Boolean),
        (json!(false), Found::Boolean),
        (json!(7), Found::Number),
        (json!(-0.5), Found::Number),
        (json!(""), Found::String),
        (json!("null"), Found::String),
        (json!([]), Found::Array),
        (json!([null]), Found::Array),
        (json!({}), Found::Object),
        (json!({"missing": null}), Found::Object),
    ] {
        assert_eq!(Found::of(&value), kind, "{value}");
    }
}
