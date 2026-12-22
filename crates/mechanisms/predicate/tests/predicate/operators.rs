// SPDX-License-Identifier: Apache-2.0
//! What each operator says of a subject that is there: the operators' table, row by row.

use kinegraph_predicate::{Comparand, Pattern, Test};
use serde_json::{Value, json};

use crate::BOUNDS;

/// Returns, for each subject, whether `test` holds of it.
fn held(test: &Test, subjects: &[Value]) -> Vec<bool> {
    subjects
        .iter()
        .map(|subject| test.holds(Some(subject)))
        .collect()
}

/// Returns the comparand of a number.
fn number(value: f64) -> Comparand {
    Comparand::Number(serde_json::Number::from_f64(value).unwrap())
}

/// `equals` holds of a value of the same type and the same value, however a number is written, and of nothing else; `not_equals` holds exactly where it does not.
///
/// Scenario: `equals 1` and `not_equals 1` of `1`, `1.0`, `1.5`, `1.0000000000000002` and `0.9999999999999999`, the steps above and below 1, `true`, `"1"`, `null` and `[1]`; `equals` of an object of the same keys in another order.
///
/// Expected behavior:
/// - `equals 1` holds of 1 and 1.0 alone, even of no number a step from 1, and `not_equals 1` of the rest;
/// - the object equals the one of its keys in another order.
#[test]
fn equals_holds_of_the_same_value_of_the_same_type() {
    let subjects = [
        json!(1),
        json!(1.0),
        json!(1.5),
        json!(1.000_000_000_000_000_2),
        json!(0.999_999_999_999_999_9),
        json!(true),
        json!("1"),
        json!(null),
        json!([1]),
    ];

    assert_eq!(
        held(&Test::Equals(json!(1)), &subjects),
        [true, true, false, false, false, false, false, false, false]
    );
    assert_eq!(
        held(&Test::NotEquals(json!(1)), &subjects),
        [false, false, true, true, true, true, true, true, true]
    );
    assert!(
        Test::Equals(json!({"a": 1, "b": [true]})).holds(Some(&json!({"b": [true], "a": 1.0})))
    );
}

/// An ordering holds of a subject of its value's type alone: a number against a number and a text against a text, by code point.
///
/// Scenario: each of the four orderings against the number 2, of 1, 2, 2.5, "3" and true; and `greater_than "b"` of "c", "B" and 3.
///
/// Expected behavior:
/// - each ordering against 2 holds of the numbers that stand so to it, and never of "3" or true;
/// - `greater_than "b"` holds of "c" alone, since "B" comes before "b" and 3 is no text.
#[test]
fn an_ordering_holds_of_a_subject_of_its_value_s_type_alone() {
    let subjects = [json!(1), json!(2), json!(2.5), json!("3"), json!(true)];

    assert_eq!(
        held(&Test::GreaterThan(number(2.0)), &subjects),
        [false, false, true, false, false]
    );
    assert_eq!(
        held(&Test::GreaterThanOrEqual(number(2.0)), &subjects),
        [false, true, true, false, false]
    );
    assert_eq!(
        held(&Test::LessThan(number(2.0)), &subjects),
        [true, false, false, false, false]
    );
    assert_eq!(
        held(&Test::LessThanOrEqual(number(2.0)), &subjects),
        [true, true, false, false, false]
    );
    assert_eq!(
        held(
            &Test::GreaterThan(Comparand::Text("b".to_owned())),
            &[json!("c"), json!("B"), json!(3)]
        ),
        [true, false, false]
    );
}

/// `in` holds of a subject equal to one of its values, by the one equality; `not_in` holds exactly where it does not.
///
/// Scenario: `in [1, null, "a"]` and `not_in` of the same, of 1.0, null, "a", true and "1".
///
/// Expected behavior:
/// - `in` holds of 1.0, null and "a";
/// - `not_in` holds of true and "1".
#[test]
fn in_holds_of_a_subject_equal_to_one_of_its_values() {
    let values = vec![json!(1), json!(null), json!("a")];
    let subjects = [json!(1.0), json!(null), json!("a"), json!(true), json!("1")];

    assert_eq!(
        held(&Test::In(values.clone()), &subjects),
        [true, true, true, false, false]
    );
    assert_eq!(
        held(&Test::NotIn(values), &subjects),
        [false, false, false, true, true]
    );
}

/// `contains` holds of a text that holds a text, a list that holds an equal item, and an object that has a key; `not_contains` holds exactly where it does not.
///
/// Scenario: `contains "b"` of `"abc"`, `["b"]`, `{"b": 1}`, `{"a": "b"}` and `"xyz"`; `contains 1` of `[1.0]`, `[true]`, `"1"` and `1`.
///
/// Expected behavior:
/// - `contains "b"` holds of the text, the list and the object with the key, not of the object with the value nor of the other text;
/// - `contains 1` holds of `[1.0]` alone;
/// - `not_contains` holds exactly where `contains` does not.
#[test]
fn contains_holds_of_a_text_a_list_or_an_object_that_holds_the_value() {
    let texts = [
        json!("abc"),
        json!(["b"]),
        json!({"b": 1}),
        json!({"a": "b"}),
        json!("xyz"),
    ];
    let numbers = [json!([1.0]), json!([true]), json!("1"), json!(1)];

    assert_eq!(
        held(&Test::Contains(json!("b")), &texts),
        [true, true, true, false, false]
    );
    assert_eq!(
        held(&Test::NotContains(json!("b")), &texts),
        [false, false, false, true, true]
    );
    assert_eq!(
        held(&Test::Contains(json!(1)), &numbers),
        [true, false, false, false]
    );
    assert_eq!(
        held(&Test::NotContains(json!(1)), &numbers),
        [false, true, true, true]
    );
}

/// `starts_with`, `ends_with` and `matches` hold of a text alone, and a pattern is found anywhere in it.
///
/// Scenario: `starts_with "ab"`, `ends_with "bc"` and `matches "b+"` of `"abc"`, `"cab"`, `"bcab"`, `["abc"]` and `12`.
///
/// Expected behavior:
/// - `starts_with` holds of `"abc"` alone, `ends_with` of `"abc"` alone, though `"bcab"` holds "bc" and `"cab"` holds "ab", and `matches` of the three texts;
/// - none holds of the list or the number.
#[test]
fn the_tests_of_a_text_hold_of_a_text_alone() {
    let subjects = [
        json!("abc"),
        json!("cab"),
        json!("bcab"),
        json!(["abc"]),
        json!(12),
    ];

    assert_eq!(
        held(&Test::StartsWith("ab".to_owned()), &subjects),
        [true, false, false, false, false]
    );
    assert_eq!(
        held(&Test::EndsWith("bc".to_owned()), &subjects),
        [true, false, false, false, false]
    );
    assert_eq!(
        held(
            &Test::Matches(Pattern::new("b+", BOUNDS).unwrap()),
            &subjects
        ),
        [true, true, true, false, false]
    );
}

/// `is_null` and `is_not_null` tell null from the rest, and `is_truthy` holds of a value that is none of null, false, zero, an empty text, an empty list and an empty object.
///
/// Scenario: each of `null`, `false`, `0`, `0.0`, `""`, `[]` and `{}`, then `true`, `0.5`, `"0"`, `[0]` and `{"a": null}`.
///
/// Expected behavior:
/// - `exists` holds of each;
/// - `is_null` holds of null alone, and `is_not_null` of the rest;
/// - `is_truthy` holds of the last five alone, and `is_falsy` of the first seven.
#[test]
fn the_tests_of_a_value_s_presence_tell_null_and_truthy_values() {
    let subjects = [
        json!(null),
        json!(false),
        json!(0),
        json!(0.0),
        json!(""),
        json!([]),
        json!({}),
        json!(true),
        json!(0.5),
        json!("0"),
        json!([0]),
        json!({"a": null}),
    ];
    let first_seven = |kept: bool| -> Vec<bool> { (0..12).map(|at| (at < 7) == kept).collect() };

    assert_eq!(held(&Test::Exists, &subjects), [true; 12]);
    assert_eq!(held(&Test::NotExists, &subjects), [false; 12]);
    assert_eq!(
        held(&Test::IsNull, &subjects),
        (0..12).map(|at| at == 0).collect::<Vec<_>>()
    );
    assert_eq!(
        held(&Test::IsNotNull, &subjects),
        (0..12).map(|at| at != 0).collect::<Vec<_>>()
    );
    assert_eq!(held(&Test::IsTruthy, &subjects), first_seven(false));
    assert_eq!(held(&Test::IsFalsy, &subjects), first_seven(true));
}
