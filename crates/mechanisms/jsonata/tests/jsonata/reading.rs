// SPDX-License-Identifier: Apache-2.0
//! What a path reads from a value, as `JSONata` reads it: a missing value stays missing, an index counts from either end, and a step through a list is taken in each item.

use kinegraph_jsonata::Path;
use serde_json::{Value, json};

use crate::BOUNDS;

/// Returns what the path `text` reads from `data`.
fn read(text: &str, data: &Value) -> Option<Value> {
    Path::parse(text, BOUNDS)
        .unwrap()
        .evaluate(data.as_object().unwrap())
        .unwrap()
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
