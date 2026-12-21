// SPDX-License-Identifier: Apache-2.0
//! A value that `serde_json` writes is parsed back into itself, each number as the double nearest to it, and every value in it is located.

use kinegraph_check::{Pointer, parse};
use proptest::collection::vec;
use proptest::num::f64::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::test_runner::{Config, TestRunner};
use proptest::{prop_assert, prop_assert_eq};
use serde_json::{Map, Number, Value};

use crate::parsing::FILE;

/// Returns a runner of 256 cases that writes no file of the cases that failed.
fn runner() -> TestRunner {
    TestRunner::new(Config {
        failure_persistence: None,
        ..Config::default()
    })
}

/// Returns values nested three deep: any finite double, any 64-bit integer, and texts and keys of any characters.
fn values() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        (POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO).prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        any::<u64>().prop_map(Value::from),
        "(?s).{0,6}".prop_map(Value::String),
    ];
    leaf.prop_recursive(3, 32, 4, |inner| {
        prop_oneof![
            vec(inner.clone(), 0..4).prop_map(Value::Array),
            vec(("(?s).{0,4}", inner), 0..4)
                .prop_map(|fields| Value::Object(fields.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

/// Returns `value` with each number as the double nearest to it.
fn doubles(value: &Value) -> Value {
    match value {
        Value::Number(number) => Value::Number(Number::from_f64(number.as_f64().unwrap()).unwrap()),
        Value::Array(items) => Value::Array(items.iter().map(doubles).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, item)| (key.clone(), doubles(item)))
                .collect(),
        ),
        Value::Null | Value::Bool(_) | Value::String(_) => value.clone(),
    }
}

/// Returns the pointer to each value in `value`, the whole first.
fn pointers(value: &Value, at: &Pointer, found: &mut Vec<Pointer>) {
    found.push(at.clone());
    match value {
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                pointers(item, &at.index(index), found);
            }
        }
        Value::Object(fields) => {
            for (key, item) in fields {
                pointers(item, &at.key(key), found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// A value written by `serde_json`, compact or pretty, is parsed back into itself, and every value in it is located.
///
/// Scenario: 256 generated values are each written by `serde_json` compact and pretty, and each text is parsed as a file's.
///
/// Expected behavior:
/// - each text is parsed into the value, each number the double nearest to it;
/// - each value in it, the whole among them, has a location.
#[test]
fn a_value_that_serde_json_writes_is_parsed_back_into_itself() {
    runner()
        .run(&values(), |value| {
            for text in [
                serde_json::to_string(&value).unwrap(),
                serde_json::to_string_pretty(&value).unwrap(),
            ] {
                let parsed = parse(&text, Some(FILE)).unwrap();
                prop_assert_eq!(parsed.value(), &doubles(&value));
                let mut found = Vec::new();
                pointers(&value, &Pointer::root(), &mut found);
                for at in found {
                    prop_assert!(parsed.location(&at).is_some(), "{} in {}", at, text);
                }
            }
            Ok(())
        })
        .unwrap();
}
