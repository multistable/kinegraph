// SPDX-License-Identifier: Apache-2.0
//! A value that `serde_json` writes is parsed back into itself, each number as the double nearest to it, kept whole where it is a whole number of at most 2^53, and every value in it is located.

use json_strategies::values;
use kinegraph_check::parse;
use pointer::Pointer;
use proptest::test_runner::TestRunner;
use proptest::{prop_assert, prop_assert_eq};
use serde_json::{Number, Value};

use crate::parsing::FILE;

/// The largest magnitude to which every whole number is a double: 2^53. It is the property's own, not `number::EXACT_UP_TO`, since an oracle is not the code that it judges.
const EXACT_UP_TO: f64 = 9_007_199_254_740_992.0;

/// Returns `number` as the double nearest to it, as a whole number where that double has no fraction and a magnitude of at most 2^53.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a double with no fraction and a magnitude of at most 2^53 is held exactly by an integer of 64 bits, of its sign"
)]
fn kept(number: &Number) -> Number {
    let double = number.as_f64().unwrap();
    if double.fract() != 0.0 || double.abs() > EXACT_UP_TO {
        Number::from_f64(double).unwrap()
    } else if double >= 0.0 {
        Number::from(double as u64)
    } else {
        Number::from(double as i64)
    }
}

/// Returns `value` with each number as [`kept`] gives it.
fn doubles(value: &Value) -> Value {
    match value {
        Value::Number(number) => Value::Number(kept(number)),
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
/// - each text is parsed into the value, each number the double nearest to it, kept whole where it is a whole number of at most 2^53;
/// - each value in it, the whole among them, has a location.
#[test]
fn a_value_that_serde_json_writes_is_parsed_back_into_itself() {
    TestRunner::default()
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
