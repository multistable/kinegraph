// SPDX-License-Identifier: Apache-2.0
//! What a path reads from a value, as `JSONata` reads it: a missing value stays missing, an index counts from either end, a step through a list is taken in each item, no read fails, and an object that holds `__tuple__: true` is read as the crate's tuple; and, of the crate's values of today, indexes on a path that reaches nothing give nothing.

use json_strategies::values;
use kinegraph_jsonata::{Expression, Path};
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, prop_oneof};
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use serde_json::{Map, Value, json};

use crate::BOUNDS;

/// Returns what the path `text` reads from `data`.
fn read(text: &str, data: &Value) -> Option<Value> {
    Path::parse(text, BOUNDS)
        .unwrap()
        .evaluate(data.as_object().unwrap())
}

/// A value that is missing is `None`, and a null that is there is null.
///
/// Scenario: an object with a key whose value is null; it is read at that key, at a key that it does not hold, and through that key.
///
/// Expected behavior:
/// - the key that holds null gives null;
/// - the key that it does not hold, and the key through it, give `None`.
#[test]
fn a_missing_value_is_none_and_a_null_is_null() {
    let data = json!({"order": {"note": null}});

    assert_eq!(read("order.note", &data), Some(Value::Null));
    assert_eq!(read("order.other", &data), None);
    assert_eq!(read("order.note.more", &data), None);
}

/// A path reads the value at its keys, whole, and `$` at its start reads from the same place as the path without it.
///
/// Scenario: an object read at a whole number, at a fraction, at an object, and at a key in backticks, each with `$.` in front and without.
///
/// Expected behavior:
/// - each gives the value at its keys;
/// - a whole number is given as a whole number, and a fraction as it is.
#[test]
fn a_path_reads_the_value_at_its_keys() {
    let data = json!({"order": {"total": 1200, "rate": 0.5, "customer": {"id": "c-1"}, "gift wrap": true}});

    for prefix in ["", "$."] {
        assert_eq!(
            read(&format!("{prefix}order.total"), &data),
            Some(json!(1200))
        );
        assert_eq!(
            read(&format!("{prefix}order.rate"), &data),
            Some(json!(0.5))
        );
        assert_eq!(
            read(&format!("{prefix}order.customer"), &data),
            Some(json!({"id": "c-1"}))
        );
        assert_eq!(
            read(&format!("{prefix}order.`gift wrap`"), &data),
            Some(json!(true))
        );
    }
}

/// An index counts from the start of a list where it is 0 or more, and from its end where it is negative; one past either end gives nothing.
///
/// Scenario: a list of three items, read at 0, 2, 3, -1, -3 and -4.
///
/// Expected behavior:
/// - 0 and 2 give the first and the last item, and -1 and -3 the last and the first;
/// - 3 and -4 give `None`.
#[test]
fn an_index_counts_from_the_start_or_from_the_end() {
    let data = json!({"items": ["a", "b", "c"]});

    assert_eq!(read("items[0]", &data), Some(json!("a")));
    assert_eq!(read("items[2]", &data), Some(json!("c")));
    assert_eq!(read("items[3]", &data), None);
    assert_eq!(read("items[-1]", &data), Some(json!("c")));
    assert_eq!(read("items[-3]", &data), Some(json!("a")));
    assert_eq!(read("items[-4]", &data), None);
}

/// An index into a value that is no list reads it as a list of one.
///
/// Scenario: an object and a text, each read at the index 0, at -1 and at 1.
///
/// Expected behavior:
/// - 0 and -1 give the value itself;
/// - 1 gives `None`.
#[test]
fn an_index_into_a_value_that_is_no_list_reads_it_as_a_list_of_one() {
    let data = json!({"order": {"id": "o-1"}, "note": "late"});

    assert_eq!(read("order[0]", &data), Some(json!({"id": "o-1"})));
    assert_eq!(read("order[-1]", &data), Some(json!({"id": "o-1"})));
    assert_eq!(read("order[1]", &data), None);
    assert_eq!(read("note[0]", &data), Some(json!("late")));
    assert_eq!(read("note[1]", &data), None);
}

/// `jsonata-core` gives nothing for a filter of indexes on a path that reaches nothing, where `JSONata` gives a missing value for each index that is at least -1 and below 1, and JSON writes them as a list of nulls: rounded down, and counted from the end of a list of one where it is below 0, such an index comes to 0. This holds the crate's values of today; a release that gives `JSONata`'s values makes this check fail.
///
/// Scenario: `a.b[[0, 0]]` and `a.b[[-1, 0.5]]`, each parsed as an expression and evaluated over an object whose `a` is an empty object.
///
/// Expected behavior:
/// - each gives nothing.
#[test]
fn indexes_on_a_path_to_nothing_give_nothing() {
    for text in ["a.b[[0, 0]]", "a.b[[-1, 0.5]]"] {
        let expression = Expression::parse(text, BOUNDS).unwrap();

        // `JSONata`: two missing values, which JSON writes as `[null, null]`.
        assert_eq!(expression.evaluate(&json!({"a": {}})), Ok(None), "{text}");
    }
}

/// A key that reaches into a list is read in each of its items, and where one item alone has it, its value is given alone.
///
/// Scenario: a list of three items, two of which have an `id`; and a list of one item with an `id`.
///
/// Expected behavior:
/// - the first gives the list of the two ids;
/// - the second gives the one id, not a list of it.
#[test]
fn a_key_that_reaches_into_a_list_is_read_in_each_item() {
    let many = json!({"items": [{"id": 1}, {"other": 2}, {"id": 3}]});
    let one = json!({"items": [{"id": 1}]});

    assert_eq!(read("items.id", &many), Some(json!([1, 3])));
    assert_eq!(read("items.id", &one), Some(json!(1)));
}

/// An object that holds `__tuple__: true` is read as `jsonata-core`'s own tuple, where `JSONata` reads it as any object: a difference of the crate's, which this holds as it stands today.
///
/// Scenario: `a.x` over `{"a": {"@": {"x": 9}, "__tuple__": true, "x": 3}}`.
///
/// Expected behavior:
/// - it reads 9, the `x` of the object at `@`, where `JSONata` reads 3.
#[test]
fn an_object_that_holds_tuple_true_is_read_as_the_crate_s_tuple() {
    let data = json!({"a": {"@": {"x": 9}, "__tuple__": true, "x": 3}});

    // `JSONata`: 3.
    assert_eq!(read("a.x", &data), Some(json!(9)));
}

/// Returns the keys that the generated paths and values share: two plain names, and any text of 1 to 4 characters but a backtick, which a path writes between backticks.
fn keys() -> impl Strategy<Value = String> {
    prop_oneof![Just("a".to_owned()), Just("b".to_owned()), "(?s)[^`]{1,4}"]
}

/// Returns values of every form, nested three deep at most, whose objects are keyed by [`keys`], so that a generated path reaches into them.
fn keyed() -> impl Strategy<Value = Value> {
    values().prop_recursive(3, 32, 4, |inner| {
        prop_oneof![
            vec(inner.clone(), 0..4).prop_map(Value::Array),
            vec((keys(), inner), 0..4)
                .prop_map(|fields| Value::Object(fields.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

/// Returns the texts of paths: a key, and then up to four keys and indexes, each index from -4 to 3 or one of the two largest that a path writes, 2^53 and its negative.
fn paths() -> impl Strategy<Value = String> {
    let key = || {
        keys().prop_map(|key| {
            if key == "a" || key == "b" {
                key
            } else {
                format!("`{key}`")
            }
        })
    };
    let index = prop_oneof![
        (-4_i64..4).prop_map(|index| format!("[{index}]")),
        Just("[9007199254740992]".to_owned()),
        Just("[-9007199254740992]".to_owned()),
    ];
    let step = prop_oneof![key().prop_map(|key| format!(".{key}")), index];
    (key(), vec(step, 0..5)).prop_map(|(first, rest)| format!("{first}{}", rest.concat()))
}

/// No path fails as it is read over a value of JSON: the expression that the path is gives a value or nothing over it, and the path reads the same.
///
/// Scenario: 256 generated objects, whose values are of every form and nested three deep, keyed so that paths reach into them, each read at a generated path of keys, small indexes from either end and the two largest indexes.
///
/// Expected behavior:
/// - the path's expression never fails over the object;
/// - the path reads what the expression gives.
#[test]
fn no_path_fails_over_any_value_of_json() {
    let data =
        vec((keys(), keyed()), 0..4).prop_map(|fields| fields.into_iter().collect::<Map<_, _>>());
    TestRunner::default()
        .run(&(paths(), data), |(text, data)| {
            let path = Path::parse(&text, BOUNDS).unwrap();
            let expression = Expression::parse(&text, BOUNDS).unwrap();
            let given = expression.evaluate(&Value::Object(data.clone()));
            prop_assert_eq!(given.clone().map(|_| ()), Ok(()), "{}", text);
            prop_assert_eq!(path.evaluate(&data), given.ok().flatten(), "{}", text);
            Ok(())
        })
        .unwrap();
}
