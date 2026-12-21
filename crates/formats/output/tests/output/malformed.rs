// SPDX-License-Identifier: Apache-2.0
//! What `malformed` found, against the definition that the problem's schema publishes for it: two impls written by hand, a value's and a schema's, held to say the same eight words.

use found::Found;
use kinegraph_output::{MalformedFound, generated};
use serde_json::{Value, json};

use crate::schemas::complaints_of_at;

/// Where the crate writes the schema of a problem.
const SCHEMA: &str = "contracts/schemas/problem.v1.json";

/// The seven kinds that a violation says, each a case of `Found`.
const KINDS: [Found; 7] = [
    Found::Null,
    Found::Boolean,
    Found::Number,
    Found::String,
    Found::Array,
    Found::Object,
    Found::Missing,
];

/// Returns the eight cases of what `malformed` finds: each kind, then a body that is not JSON.
fn cases() -> Vec<MalformedFound> {
    let kinds = KINDS.into_iter().map(MalformedFound::Kind);
    kinds.chain([MalformedFound::NotJson]).collect()
}

/// Returns what a value writes as JSON, or null where it cannot be written.
fn written<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// Returns the schema of a problem that the crate generates, or null where it generates none.
fn problem_schema() -> Value {
    (generated().into_iter())
        .find(|file| file.path == SCHEMA)
        .and_then(|file| serde_json::from_str(&file.text).ok())
        .unwrap_or(Value::Null)
}

/// Each case of what `malformed` finds is written as its word, which the published definition takes, and a text that is none of the eight is not taken.
///
/// Scenario: each of the eight cases is written as JSON and validated against the definition `MalformedFound` of the problem's schema, read alone; then the texts `a text` and `not json` are validated against it.
///
/// Expected behavior:
/// - a kind is written as `Found`'s own word, and a body that is not JSON as `not JSON`, the case's constant, each case named by a match that a case added would fail to build;
/// - each of the eight passes the definition;
/// - each of the two other texts does not.
#[test]
fn each_case_is_written_as_the_published_definition_takes_it() {
    let words: Vec<Value> = cases().iter().map(written).collect();
    let expected = |case: &MalformedFound| match case {
        MalformedFound::Kind(kind) => written(kind),
        MalformedFound::NotJson => json!("not JSON"),
    };

    assert_eq!(words, cases().iter().map(expected).collect::<Vec<_>>());
    assert_eq!(MalformedFound::NOT_JSON, "not JSON");
    for word in &words {
        assert_eq!(
            complaints_of_at(SCHEMA, "MalformedFound", word),
            Ok(Vec::new()),
            "{word}"
        );
    }
    for other in [json!("a text"), json!("not json")] {
        let complaints = complaints_of_at(SCHEMA, "MalformedFound", &other).unwrap();

        assert!(!complaints.is_empty(), "{other}");
    }
}

/// The definition of what `malformed` finds is `Found`'s seven words and the one text of a body that is not JSON, and the details' `found` is that definition.
///
/// Scenario: the problem's schema that the crate generates is read: `MalformedDetails`' `found`, the definition `MalformedFound`, and the definition `Found` that it refers to.
///
/// Expected behavior:
/// - `found` refers to `MalformedFound`;
/// - `MalformedFound` is any of two members: a reference to `Found`, and a string whose one value is the case's constant;
/// - the words of `Found`'s definition are those that the seven kinds write.
#[test]
fn the_definition_states_founds_seven_words_and_not_json() {
    let schema = problem_schema();
    let defs = &schema["$defs"];
    let members = defs["MalformedFound"]["anyOf"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let words: Vec<Value> = (defs["Found"]["oneOf"].as_array().into_iter().flatten())
        .map(|word| word["const"].clone())
        .collect();

    assert_eq!(
        defs["MalformedDetails"]["properties"]["found"]["$ref"],
        json!("#/$defs/MalformedFound")
    );
    assert_eq!(members.len(), 2);
    assert_eq!(members[0]["$ref"], json!("#/$defs/Found"));
    assert_eq!(
        (&members[1]["type"], &members[1]["const"]),
        (&json!("string"), &json!(MalformedFound::NOT_JSON))
    );
    assert_eq!(words, KINDS.iter().map(written).collect::<Vec<_>>());
}
