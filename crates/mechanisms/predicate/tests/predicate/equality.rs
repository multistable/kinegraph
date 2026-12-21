// SPDX-License-Identifier: Apache-2.0
//! Values are equal in one way: every test that compares two values says the same of a pair, and no test changes a value's type to compare it.

use json_strategies::{changed, twins};
use kinegraph_predicate::Test;
use proptest::prelude::any;
use proptest::test_runner::{Config, TestRunner};
use proptest::{prop_assert, prop_assert_eq};
use serde_json::{Value, json};

/// Returns a runner of 256 cases that writes no file of the cases that failed.
fn runner() -> TestRunner {
    TestRunner::new(Config {
        failure_persistence: None,
        ..Config::default()
    })
}

/// Returns what each test that compares says of `subject` against `value`: `equals`, `not_equals`, `in` a list of it, and `contains` in a list of the subject.
fn compared(subject: &Value, value: &Value) -> [bool; 4] {
    [
        Test::Equals(value.clone()).holds(Some(subject)),
        !Test::NotEquals(value.clone()).holds(Some(subject)),
        Test::In(vec![value.clone()]).holds(Some(subject)),
        Test::Contains(value.clone()).holds(Some(&Value::Array(vec![subject.clone()]))),
    ]
}

/// Two values made equal by construction are equal by every test that compares, whichever side is the subject, however each number is written and in whatever order an object's keys stand.
///
/// Scenario: 256 pairs of generated values, nested three deep, the same on each side but for each whole number, written as `1` or as `1.0` on each side, and the order of each object's keys, reversed on one side.
///
/// Expected behavior:
/// - `equals`, `in` and `contains` hold, and `not_equals` does not, each way round.
#[test]
fn values_made_equal_are_equal_by_every_test_that_compares() {
    runner()
        .run(&twins(), |(one, other)| {
            prop_assert_eq!(compared(&one, &other), [true; 4]);
            prop_assert_eq!(compared(&other, &one), [true; 4]);
            Ok(())
        })
        .unwrap();
}

/// A value changed at one position, in its type or its value, is equal to it by no test that compares, whichever side is the subject.
///
/// Scenario: 256 generated values, each beside a copy changed at one position that a seed chooses: a leaf in its type or its value, a list or an object in its length or one of its items, or any of them in its type.
///
/// Expected behavior:
/// - `equals`, `in` and `contains` do not hold, and `not_equals` does, each way round.
#[test]
fn a_value_changed_at_one_position_is_equal_by_no_test() {
    runner()
        .run(&(twins(), any::<u64>()), |((one, _), seed)| {
            let other = changed(&one, seed);
            prop_assert!(one != other);
            prop_assert_eq!(compared(&one, &other), [false; 4]);
            prop_assert_eq!(compared(&other, &one), [false; 4]);
            Ok(())
        })
        .unwrap();
}

/// No value changes its type to be compared: a boolean, a text, null and a list each equal no number, nor a value of another type that reads the same.
///
/// Scenario: the pairs `true` and `1`, `false` and `0`, `"1"` and `1`, `null` and `0`, `null` and `false`, `""` and `null`, `"true"` and `true`, `[1]` and `1`, `{}` and `[]`, and `"null"` and `null`.
///
/// Expected behavior:
/// - no test that compares holds of either pair, either way round.
#[test]
fn no_value_changes_its_type_to_be_compared() {
    let pairs = [
        (json!(true), json!(1)),
        (json!(false), json!(0)),
        (json!("1"), json!(1)),
        (json!(null), json!(0)),
        (json!(null), json!(false)),
        (json!(""), json!(null)),
        (json!("true"), json!(true)),
        (json!([1]), json!(1)),
        (json!({}), json!([])),
        (json!("null"), json!(null)),
    ];

    for (one, other) in pairs {
        assert_eq!(compared(&one, &other), [false; 4], "{one} and {other}");
        assert_eq!(compared(&other, &one), [false; 4], "{other} and {one}");
    }
}
