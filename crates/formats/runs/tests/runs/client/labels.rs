// SPDX-License-Identifier: Apache-2.0
//! A run's labels and a start's key, as a server reads them from a start's body, against starts §1 and §3 and bounds §1, whose bound of a value is read from the page.

use std::collections::BTreeMap;

use kinegraph_runs::{LabelName, Labels, StartKey};
use serde_json::{Value, json};

use crate::literals::read;

/// A label's name is read where it is written as a space's name is, and refused otherwise.
///
/// Scenario: names written as principals §1 writes a space's, one of 63 characters among them, and names that are not, one of 64 among them, are read as a label's name.
///
/// Expected behavior:
/// - `team`, `team-a_2`, `2026` and the one of 63 are read, each as written, and written back as the same text;
/// - `Team`, `a--b`, `-a`, `a_`, `a b`, the empty text, the one of 64 and an integer are refused.
#[test]
fn a_label_s_name_is_written_as_a_space_s_name_is() {
    let longest = "a".repeat(63);
    for name in ["team", "team-a_2", "2026", longest.as_str()] {
        let read_back = read::<LabelName>(&json!(name));
        assert_eq!(read_back.as_ref().map(LabelName::as_str), Some(name));
        assert_eq!(read_back.map(|name| json!(name)), Some(json!(name)));
    }
    for refused in [
        json!("Team"),
        json!("a--b"),
        json!("-a"),
        json!("a_"),
        json!("a b"),
        json!(""),
        json!("a".repeat(64)),
        json!(1),
    ] {
        assert_eq!(read::<LabelName>(&refused), None, "{refused}");
    }
}

/// Labels are read as an object of names with their texts, and refused where a name is not a label's, a text is not text, or a text is past a value's bound.
///
/// Scenario: an object of two labels, given in the order opposite to their names', an empty object, one whose text takes exactly 1,048,576 bytes written as JSON with its quotes, one whose text takes a byte more, one with a name that is not a label's, one whose text is a number, and a list, are read as labels.
///
/// Expected behavior:
/// - the two labels are read, each with its text, and written back as an object in the order of their names;
/// - the empty object is read as no label, and is empty;
/// - the text at the bound is read, and the one past it is refused;
/// - the name that is not a label's, the number and the list are refused.
#[test]
fn labels_are_names_with_texts_within_a_value_s_bound() {
    let two = read::<Labels>(&json!({"team": "billing", "region": "eu-1"})).unwrap();
    assert_eq!(
        two.as_map()
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str()))
            .collect::<Vec<_>>(),
        [("region", "eu-1"), ("team", "billing")]
    );
    assert_eq!(
        serde_json::to_string(&two).unwrap(),
        r#"{"region":"eu-1","team":"billing"}"#
    );
    assert!(read::<Labels>(&json!({})).unwrap().is_empty());

    let at_bound = "a".repeat(Labels::MOST_TEXT_BYTES - 2);
    let past_bound = "a".repeat(Labels::MOST_TEXT_BYTES - 1);
    assert!(read::<Labels>(&json!({ "note": at_bound })).is_some());
    assert_eq!(read::<Labels>(&json!({ "note": past_bound })), None);

    for refused in [
        json!({"Team": "billing"}),
        json!({"team": 1}),
        json!(["team"]),
    ] {
        assert_eq!(read::<Labels>(&refused), None, "{refused}");
    }
}

/// A label's text is counted as JSON writes it, so a text whose characters JSON escapes is counted with its escapes.
///
/// Scenario: labels are made of one text of 524,287 quotes, which JSON writes as 1,048,576 bytes with its own quotes, and of one quote more.
///
/// Expected behavior:
/// - the first is made, and the second is not.
#[test]
fn a_label_s_text_is_counted_as_json_writes_it() {
    let labels = |quotes: usize| {
        Labels::new(BTreeMap::from([(
            "note".parse().unwrap(),
            "\"".repeat(quotes),
        )]))
    };

    assert!(labels(524_287).is_some());
    assert_eq!(labels(524_288), None);
}

/// A start's key is read as its text where it holds a character, and an empty one is refused.
///
/// Scenario: the texts `order-42` and a key of 100,000 characters, the empty text and a number are read as a start's key.
///
/// Expected behavior:
/// - the two texts are read, each as written: nothing bounds a key but a body's bound (starts §3);
/// - the empty text and the number are refused.
#[test]
fn a_start_s_key_is_a_text_of_a_character_at_least() {
    let long = "k".repeat(100_000);
    for key in ["order-42", long.as_str()] {
        assert_eq!(
            read::<StartKey>(&json!(key)).as_ref().map(StartKey::as_str),
            Some(key)
        );
    }
    for refused in [json!(""), json!(42), Value::Null] {
        assert_eq!(read::<StartKey>(&refused), None, "{refused}");
    }
}

/// The page of the language's bounds.
const BOUNDS: &str = include_str!("../../../../../../docs/spec/bounds.md");

/// The bound of a label's text is a value's bound, as bounds §1 writes it, so that the published language states it as the page does.
///
/// Scenario: bounds §1 is read for the number between "**A value is at most " and " bytes,", with its grouping commas taken out.
///
/// Expected behavior:
/// - it is `Labels::MOST_TEXT_BYTES`.
#[test]
fn a_label_s_text_is_held_to_the_bound_that_bounds_writes_of_a_value() {
    let written = (BOUNDS.split_once("**A value is at most "))
        .and_then(|(_, rest)| rest.split_once(" bytes,"))
        .map(|(number, _)| number.replace(',', ""));

    assert_eq!(written, Some(Labels::MOST_TEXT_BYTES.to_string()));
}
