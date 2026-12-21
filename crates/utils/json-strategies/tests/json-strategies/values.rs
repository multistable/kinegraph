// SPDX-License-Identifier: Apache-2.0
//! Across the values that `values` gives, each form that JSON writes occurs, a value nested three deep, and an object whose keys are not in sorted order.

use kinegraph_json_strategies::values;
use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;
use serde_json::Value;

/// A form that a value may take: its name, and whether a value takes it.
type Form = (&'static str, fn(&Value) -> bool);

/// Returns how deep `value` nests: a leaf none, a list or an object one more than its deepest item or field.
fn depth(value: &Value) -> usize {
    match value {
        Value::Array(items) => 1 + items.iter().map(depth).max().unwrap_or(0),
        Value::Object(fields) => 1 + fields.values().map(depth).max().unwrap_or(0),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => 0,
    }
}

/// Returns `value` and every value in it.
fn within(value: &Value) -> Vec<&Value> {
    let mut found = vec![value];
    match value {
        Value::Array(items) => found.extend(items.iter().flat_map(within)),
        Value::Object(fields) => found.extend(fields.values().flat_map(within)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    found
}

/// Across the values each form occurs: null, both booleans, a fraction, a negative integer, an integer past the largest that an `i64` holds, a text and a key beyond ASCII, a list, an object, an object whose keys are not in sorted order, and a value three deep.
///
/// Scenario: 256 values are drawn from proptest's fixed seed, and every value in each is judged by its form.
///
/// Expected behavior:
/// - each of the forms above occurs in at least one.
#[test]
fn each_form_occurs_and_a_value_nested_three_deep() {
    let mut runner = TestRunner::deterministic();
    let strategy = values();
    let drawn: Vec<Value> = (0..256)
        .map(|_| strategy.new_tree(&mut runner).unwrap().current())
        .collect();
    assert!(drawn.iter().any(|value| depth(value) == 3));
    let every: Vec<&Value> = drawn.iter().flat_map(within).collect();
    let beyond_ascii = |text: &str| !text.is_ascii();
    let forms: [Form; 9] = [
        ("null", Value::is_null),
        ("true", |value| value == &Value::Bool(true)),
        ("false", |value| value == &Value::Bool(false)),
        ("a fraction", |value| {
            value.as_f64().is_some_and(|number| number.fract() != 0.0)
        }),
        ("a negative integer", |value| {
            value.as_i64().is_some_and(i64::is_negative)
        }),
        ("an integer past i64", |value| {
            value
                .as_u64()
                .is_some_and(|number| i64::try_from(number).is_err())
        }),
        ("a list", Value::is_array),
        ("an object", Value::is_object),
        ("a text beyond ASCII", |value| {
            value.as_str().is_some_and(|text| !text.is_ascii())
        }),
    ];
    for (form, holds) in forms {
        assert!(every.iter().any(|value| holds(value)), "no {form}");
    }
    let objects = || every.iter().filter_map(|value| value.as_object());
    let keys = objects().flat_map(|fields| fields.keys());
    assert!(
        keys.map(String::as_str).any(beyond_ascii),
        "no key beyond ASCII"
    );
    let unsorted = |fields: &serde_json::Map<String, Value>| {
        fields
            .keys()
            .zip(fields.keys().skip(1))
            .any(|(one, next)| one > next)
    };
    assert!(
        objects().any(unsorted),
        "no object whose keys are not in sorted order"
    );
}
