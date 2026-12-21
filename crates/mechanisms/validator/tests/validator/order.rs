// SPDX-License-Identifier: Apache-2.0
//! The one order of what a value does not meet: by pointer into the value, then by pointer into
//! the schema, step by step, with an index read as a number; and no order of keys changes it.

use kinegraph_validator::{Found, Unmet, Validator};
use pointer::Pointer;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::prop_assert_eq;
use proptest::sample::select;
use proptest::test_runner::TestRunner;
use serde_json::{Map, Value, json};

use crate::unmet;

/// Returns `value` with the keys of each of its objects in the reverse order, at every depth.
fn reversed(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(reversed).collect()),
        Value::Object(keys) => Value::Object(
            (keys.iter().rev())
                .map(|(key, value)| (key.clone(), reversed(value)))
                .collect::<Map<_, _>>(),
        ),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}

/// What a value does not meet comes by its pointer into the value, then by the keyword's pointer
/// into the schema, and the first of them is the one that describes the value.
///
/// Scenario: an object is given a key of the wrong type, two more named `a/b` and `a~b`, no key
/// that it requires, a list with items of the wrong type at indexes 2 and 10, and a number that
/// meets neither of two refinements.
///
/// Expected behavior:
/// - the eight come as `/a`, `/a~1b`, `/a~0b`, `/c`, `/list/2`, `/list/10`, and `/n` twice, by
///   `minimum` before `multipleOf`: a key compared by its text, so `a/b` before `a~b`, and
///   index 2 before index 10, read as numbers;
/// - the first is the type at `/a`.
#[test]
fn what_a_value_does_not_meet_comes_by_pointer_into_the_value_then_into_the_schema() {
    let schema = json!({
        "required": ["c"],
        "properties": {
            "n": {"multipleOf": 2, "minimum": 5},
            "list": {"items": {"type": "integer"}},
            "a~b": {"type": "integer"},
            "a/b": {"type": "integer"},
            "a": {"type": "integer"}
        }
    });
    let value = json!({
        "n": 3,
        "list": [0, 1, "2", 3, 4, 5, 6, 7, 8, 9, "10"],
        "a~b": "y",
        "a/b": "z",
        "a": "x"
    });
    let pointers: Vec<(Pointer, Pointer)> = (unmet(&schema, &value).into_iter())
        .map(|each| (each.at, each.keyword_at))
        .collect();
    let expected = [
        ("/a", "/properties/a/type"),
        ("/a~1b", "/properties/a~1b/type"),
        ("/a~0b", "/properties/a~0b/type"),
        ("/c", "/required"),
        ("/list/2", "/properties/list/items/type"),
        ("/list/10", "/properties/list/items/type"),
        ("/n", "/properties/n/minimum"),
        ("/n", "/properties/n/multipleOf"),
    ]
    .map(|(at, keyword_at)| (crate::at(at), crate::at(keyword_at)));
    assert_eq!(pointers, expected);
    let first = Unmet {
        at: crate::at("/a"),
        keyword: "type".to_owned(),
        keyword_at: crate::at("/properties/a/type"),
        expected: json!("integer"),
        found: Found::String,
    };
    assert_eq!(unmet(&schema, &value).first(), Some(&first));
}

/// Returns the values that the property is checked over: objects with up to six of the keys
/// that its schema names, or does not, each holding a value of any kind, two deep.
fn values() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i8>().prop_map(Value::from),
        (-4.0f64..4.0).prop_map(Value::from),
        "[a-c]{0,3}".prop_map(Value::String),
    ];
    let item = leaf.prop_recursive(2, 12, 3, |inner| vec(inner, 0..4).prop_map(Value::Array));
    let key = select(&["a", "b", "c", "2", "10", "z"][..]);
    vec((key, item), 0..7).prop_map(|pairs| {
        Value::Object(
            pairs
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
    })
}

/// No order of keys, in the schema or in the value, changes what a value does not meet or the
/// order in which it comes.
///
/// Scenario: 256 generated objects, each validated as generated and with its keys reversed at
/// every depth, against a schema of many keywords and against the same schema with its keys
/// reversed at every depth.
///
/// Expected behavior:
/// - the four lists are the same.
#[test]
fn no_order_of_keys_changes_what_a_value_does_not_meet() {
    let schema = json!({
        "type": "object",
        "required": ["a", "b"],
        "minProperties": 2,
        "properties": {
            "a": {"type": "string", "maxLength": 2},
            "b": {"type": "integer", "minimum": 0},
            "c": {"type": "array", "items": {"type": "integer"}, "maxItems": 2},
            "10": {"enum": [1, 2]},
            "2": {"const": null}
        },
        "additionalProperties": false
    });
    let as_written = Validator::new(&schema).unwrap();
    let turned = Validator::new(&reversed(&schema)).unwrap();
    TestRunner::default()
        .run(&values(), |value| {
            let unmet = as_written.unmet(&value);
            prop_assert_eq!(&turned.unmet(&value), &unmet);
            prop_assert_eq!(&as_written.unmet(&reversed(&value)), &unmet);
            prop_assert_eq!(&turned.unmet(&reversed(&value)), &unmet);
            Ok(())
        })
        .unwrap();
}
