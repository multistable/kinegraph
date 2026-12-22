// SPDX-License-Identifier: Apache-2.0
//! What an expression does with an operand that is missing, which is `JSONata`'s own rule, and that what is missing stays missing: no null is made of it, and what would hold it leaves it out.

use json_strategies::twins;
use kinegraph_jsonata::Expression;
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use serde_json::{Value, json};

use crate::BOUNDS;

/// Returns what `text` gives over `data`.
fn evaluated(text: &str, data: &Value) -> Option<Value> {
    Expression::parse(text, BOUNDS)
        .unwrap()
        .evaluate(data)
        .unwrap()
}

/// A test that two values are equal is false where either is missing, and so is a test that they differ, whatever the other is.
///
/// Scenario: 256 generated values, each read beside a key that the object does not hold, on each side of `=` and of `!=`.
///
/// Expected behavior:
/// - each of the four gives false.
#[test]
fn equality_and_difference_are_false_where_an_operand_is_missing() {
    TestRunner::default()
        .run(&twins(), |(there, _)| {
            let data = json!({"there": there});
            let given = [
                "there = gone",
                "gone = there",
                "there != gone",
                "gone != there",
            ]
            .map(|text| evaluated(text, &data));
            prop_assert_eq!(
                given,
                [
                    Some(Value::Bool(false)),
                    Some(Value::Bool(false)),
                    Some(Value::Bool(false)),
                    Some(Value::Bool(false))
                ]
            );
            Ok(())
        })
        .unwrap();
}

/// An ordering and arithmetic give no value where an operand is missing, and a joining of text takes it as empty text.
///
/// Scenario: a number and a text read beside a key that the object does not hold, in each ordering, in each arithmetic operator, after `-`, joined by `&` on either side, and in a template between brackets.
///
/// Expected behavior:
/// - each ordering and each arithmetic gives `None`;
/// - each joining gives the text that is there, and the template empty brackets beside it.
#[test]
fn an_ordering_and_arithmetic_give_no_value_and_a_joining_takes_empty_text() {
    let data = json!({"number": 2, "text": "ab"});
    let none = [
        "number < gone",
        "gone <= number",
        "text > gone",
        "gone >= text",
        "number + gone",
        "gone - number",
        "number * gone",
        "gone / number",
        "number % gone",
        "-gone",
    ];

    for text in none {
        assert_eq!(evaluated(text, &data), None, "{text}");
    }
    assert_eq!(evaluated("text & gone", &data), Some(json!("ab")));
    assert_eq!(evaluated("gone & text", &data), Some(json!("ab")));
    assert_eq!(evaluated("<<[{gone}]{text}>>", &data), Some(json!("[]ab")));
}

/// What is missing stays missing: an expression gives `None` for it, never null, and an object or a list that an expression builds leaves it out.
///
/// Scenario: a key that the object does not hold, read alone, given as a key's value in a built object beside one that is there, and as an item of a built list beside one that is there; and a key that holds null, read alone.
///
/// Expected behavior:
/// - the missing key gives `None`, and the key that holds null gives null;
/// - the object holds the key whose value is there alone, and the list the item that is there alone.
#[test]
fn a_built_object_or_list_leaves_out_what_is_missing() {
    let data = json!({"note": null, "total": 3});

    assert_eq!(evaluated("gone", &data), None);
    assert_eq!(evaluated("note", &data), Some(Value::Null));
    assert_eq!(
        evaluated("{\"gone\": gone, \"total\": total}", &data),
        Some(json!({"total": 3}))
    );
    assert_eq!(evaluated("[gone, total]", &data), Some(json!([3])));
}
