// SPDX-License-Identifier: Apache-2.0
//! Values are equal in one way: `=` and `!=` say the same of a pair whichever side each stands on, and neither changes a value's type to compare it.

use json_strategies::{changed, twins};
use kinegraph_jsonata::Expression;
use proptest::prelude::any;
use proptest::test_runner::{Config, TestRunner};
use proptest::{prop_assert, prop_assert_eq};
use serde_json::{Value, json};

/// Returns a runner of 256 cases that writes no file of the cases that failed.
pub(crate) fn runner() -> TestRunner {
    TestRunner::new(Config {
        failure_persistence: None,
        ..Config::default()
    })
}

/// Returns what `one = other`, `other = one`, `one != other` and `other != one` give, where `one` and `other` are read from an object that holds the two.
fn compared(one: &Value, other: &Value) -> [Option<Value>; 4] {
    let data = json!({"one": one, "other": other});
    ["one = other", "other = one", "one != other", "other != one"]
        .map(|text| Expression::parse(text).unwrap().evaluate(&data).unwrap())
}

/// Returns what [`compared`] gives where each of its four says `said`.
fn answers(said: [bool; 4]) -> [Option<Value>; 4] {
    said.map(|answer| Some(Value::Bool(answer)))
}

/// What `=`, `=` the other way round, `!=` and `!=` the other way round say of two values that are equal.
const EQUAL: [bool; 4] = [true, true, false, false];

/// What they say of two values that are not.
const UNEQUAL: [bool; 4] = [false, false, true, true];

/// Two values made equal by construction are equal by `=`, and not unequal by `!=`, whichever side each stands on, however each number is written and in whatever order an object's keys stand.
///
/// Scenario: 256 pairs of generated values, nested three deep, the same on each side but for each whole number, written as `1` or as `1.0` on each side, and the order of each object's keys, reversed on one side.
///
/// Expected behavior:
/// - `=` gives true and `!=` gives false, each way round.
#[test]
fn values_made_equal_are_equal_by_both_operators() {
    runner()
        .run(&twins(), |(one, other)| {
            prop_assert_eq!(compared(&one, &other), answers(EQUAL));
            Ok(())
        })
        .unwrap();
}

/// A value changed at one position, in its type or its value, is unequal to it by `=` and by `!=`, whichever side each stands on.
///
/// Scenario: 256 generated values, each beside a copy changed at one position that a seed chooses: a leaf in its type or its value, a list or an object in its length or one of its items, or any of them in its type.
///
/// Expected behavior:
/// - `=` gives false and `!=` gives true, each way round.
#[test]
fn a_value_changed_at_one_position_is_unequal_by_both_operators() {
    runner()
        .run(&(twins(), any::<u64>()), |((one, _), seed)| {
            let other = changed(&one, seed);
            prop_assert!(one != other);
            prop_assert_eq!(compared(&one, &other), answers(UNEQUAL));
            Ok(())
        })
        .unwrap();
}

/// No value changes its type to be compared: a boolean, a text, null and a list each equal no number, nor a value of another type that reads the same.
///
/// Scenario: the pairs `true` and `1`, `false` and `0`, `"1"` and `1`, `null` and `0`, `null` and `false`, `""` and `null`, `"true"` and `true`, `[1]` and `1`, `{}` and `[]`, and `"null"` and `null`.
///
/// Expected behavior:
/// - `=` gives false and `!=` gives true, each way round.
#[test]
fn no_value_changes_its_type_for_either_operator() {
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
        assert_eq!(
            compared(&one, &other),
            answers(UNEQUAL),
            "{one} and {other}"
        );
    }
}

/// A test of membership compares by the one equality, where its left side is a value that is neither a list nor an object, as `Gives::Membership` says that its left side takes; and it is false where either side is missing.
///
/// Scenario: a number written as `1` in a list of `1.0`; `true` in a list of `1`; `null` in a list of null; a missing key in a list, and a number in a missing key.
///
/// Expected behavior:
/// - the number is in the list, and `true` is not;
/// - null is in the list of null;
/// - each test with a missing side is false.
#[test]
fn a_test_of_membership_compares_by_the_one_equality() {
    let data = json!({"one": 1, "ones": [1.0], "unit": [1], "nulls": [null]});
    let membership = |text: &str| Expression::parse(text).unwrap().evaluate(&data).unwrap();

    assert_eq!(membership("one in ones"), Some(json!(true)));
    assert_eq!(membership("true in unit"), Some(json!(false)));
    assert_eq!(membership("null in nulls"), Some(json!(true)));
    assert_eq!(membership("gone in unit"), Some(json!(false)));
    assert_eq!(membership("one in gone"), Some(json!(false)));
}

/// `JSONata` compares a list or an object on the left of `in` by what it is, not by its value, so an object is not in a list that holds one equal to it. `Gives::Membership` says that its left side takes neither a list nor an object; this holds what the crate gives where a caller lets one stand there, as it gives it today.
///
/// Scenario: `{"p": 1} in [{"p": 1}]`.
///
/// Expected behavior:
/// - it gives false.
#[test]
fn the_crate_compares_an_object_in_a_list_by_what_it_is() {
    let expression = Expression::parse("{\"p\": 1} in [{\"p\": 1}]").unwrap();

    assert_eq!(expression.evaluate(&json!({})), Ok(Some(json!(false))));
}
