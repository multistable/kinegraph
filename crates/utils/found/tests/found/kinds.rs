// SPDX-License-Identifier: Apache-2.0
//! A value's kind is one of JSON's six, whatever the value holds, and a position's kind is that of the value that stands there, or `Missing`.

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

/// A position is found as the kind of the value that stands there, and as `Missing` where none does.
///
/// Scenario: positions of one value are asked for their kind: the whole value, a key, an index of an array, a key whose name holds `/` and `~`, a key that is not there, an index past the array's end, a position below a value that holds none, and a text that is no pointer.
///
/// Expected behavior:
/// - the empty pointer is the whole value's kind, and each position that holds a value is that value's kind, a null's included;
/// - a key that is not there, an index past the end and a position below a string are `Missing`;
/// - a text that does not begin with `/` is `Missing`.
#[test]
fn a_position_is_found_as_the_kind_of_what_stands_there_or_as_missing() {
    let value = json!({"retry": {"attempts": 3, "after": null}, "kinds": ["a", true], "a/b~c": {}});
    for (at, kind) in [
        ("", Found::Object),
        ("/retry", Found::Object),
        ("/retry/attempts", Found::Number),
        ("/retry/after", Found::Null),
        ("/kinds", Found::Array),
        ("/kinds/0", Found::String),
        ("/kinds/1", Found::Boolean),
        ("/a~1b~0c", Found::Object),
        ("/retry/first", Found::Missing),
        ("/kinds/2", Found::Missing),
        ("/kinds/0/more", Found::Missing),
        ("retry", Found::Missing),
    ] {
        assert_eq!(Found::at(&value, at), kind, "{at}");
    }
}
