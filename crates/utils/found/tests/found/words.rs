// SPDX-License-Identifier: Apache-2.0
//! Each kind is written as its word, displayed as the same word, read back from it, and listed by the schema; a word that is none of the seven is refused.

use kinegraph_found::Found;
use schemars::schema_for;
use serde_json::{Value, json};

/// The seven kinds, each with its word, in the order of the type.
const SEVEN: [(Found, &str); 7] = [
    (Found::Null, "null"),
    (Found::Boolean, "boolean"),
    (Found::Number, "number"),
    (Found::String, "string"),
    (Found::Array, "array"),
    (Found::Object, "object"),
    (Found::Missing, "missing"),
];

/// Each kind is written as its word, displayed as it, and read back from it.
///
/// Scenario: each of the seven kinds is written by `serde_json`, displayed, and its word read back.
///
/// Expected behavior:
/// - each is written as the string of its word, JSON Schema's name of its type or `missing`;
/// - each is displayed as the same word;
/// - each word is read back as its kind.
#[test]
fn each_kind_is_written_as_its_word_and_read_back() {
    for (kind, word) in SEVEN {
        assert_eq!(serde_json::to_value(kind).ok(), Some(json!(word)));
        assert_eq!(kind.to_string(), word);
        assert_eq!(
            serde_json::from_value::<Found>(json!(word)).ok(),
            Some(kind)
        );
    }
}

/// A word that is none of the seven is refused.
///
/// Scenario: words that name no kind are read: JSON Schema's `integer`, which is no kind of value, a kind's word in another case, a word of malformed details, and the empty text.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn a_word_that_is_none_of_the_seven_is_refused() {
    for word in ["integer", "Boolean", "not JSON", ""] {
        assert!(
            serde_json::from_value::<Found>(json!(word)).is_err(),
            "{word}"
        );
    }
}

/// The schema lists the seven words, and only they.
///
/// Scenario: the schema of `Found` is generated, and the words that it allows are gathered.
///
/// Expected behavior:
/// - it allows the seven words, in the order of the type, each with its case's description.
#[test]
fn the_schema_lists_the_seven_words() {
    let schema = schema_for!(Found).to_value();
    let allowed: Vec<Value> = (schema["oneOf"].as_array().into_iter().flatten())
        .filter(|case| case["description"].is_string())
        .map(|case| case["const"].clone())
        .collect();
    let seven: Vec<Value> = SEVEN.iter().map(|(_, word)| json!(word)).collect();
    assert_eq!(allowed, seven);
}
