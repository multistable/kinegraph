// SPDX-License-Identifier: Apache-2.0
//! What the schema of the worker's calls states of a value that a type of its own holds: a job's key, a run's id, a tag and an instant, each stated once and named where a call holds it.

use kinegraph_runs::{Beat, Settle, TakeReply};
use serde_json::{Value, json};

/// Returns the schema that a type states, as JSON, or null where it cannot be written.
fn schema<T: schemars::JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(T)).unwrap_or(Value::Null)
}

/// Returns where a member of a definition of a schema refers, or none where it refers nowhere.
fn refers<'s>(schema: &'s Value, definition: &str, member: &str) -> Option<&'s Value> {
    let defined = if definition.is_empty() {
        schema
    } else {
        schema.get("$defs")?.get(definition)?
    };
    defined.get("properties")?.get(member)?.get("$ref")
}

/// A call names the definition of each value that a type of its own holds, and each definition is a string that says what it is.
///
/// Scenario: the schemas of what `take` answers, of `beat` and of `settle` are generated.
///
/// Expected behavior:
/// - an attempt at an effect's work names `JobKey` for its key, `RunId` for its run, `Tag` for its tag and `Instant` for its deadline;
/// - `beat` and both bodies of `settle` name `JobKey` for their key;
/// - `JobKey`, `RunId` and `Tag` are each a string with a description, and no pattern, since no part of one is read.
#[test]
fn a_call_names_the_types_of_its_keys_ids_tags_and_instants() {
    let take_reply = schema::<TakeReply>();
    let effect = [
        ("key", "JobKey"),
        ("run", "RunId"),
        ("tag", "Tag"),
        ("deadline", "Instant"),
    ];
    for (member, definition) in effect {
        let named = json!(format!("#/$defs/{definition}"));
        assert_eq!(
            refers(&take_reply, "EffectJob", member),
            Some(&named),
            "{member}"
        );
    }
    let job_key = json!("#/$defs/JobKey");
    let beat = schema::<Beat>();
    assert_eq!(refers(&beat, "", "key"), Some(&job_key));
    let settle = schema::<Settle>();
    for body in ["SettleResult", "SettleFailure"] {
        assert_eq!(refers(&settle, body, "key"), Some(&job_key), "{body}");
    }
    for definition in ["JobKey", "RunId", "Tag"] {
        let defined = take_reply
            .get("$defs")
            .and_then(|defs| defs.get(definition));
        let stated = defined.map(|defined| {
            (
                defined.get("type"),
                defined.get("description").is_some_and(Value::is_string),
                defined.get("pattern"),
            )
        });
        assert_eq!(
            stated,
            Some((Some(&json!("string")), true, None)),
            "{definition}"
        );
    }
}

/// A violation's schema is the one that its type states: its three members and no other, `at` a pointer, and `found` one of the seven words (errors §1).
///
/// Scenario: `Violation::schema` is read.
///
/// Expected behavior:
/// - it requires `at`, `expected` and `found`, and takes no other member;
/// - `at` is a string with the pattern of RFC 6901, and `expected` a string;
/// - `found` names a definition of one of the words `null`, `boolean`, `number`, `string`, `array`, `object` and `missing`.
#[test]
fn a_violation_s_schema_is_the_one_that_its_type_states() {
    let schema = kinegraph_runs::Violation::schema();
    assert_eq!(schema["required"], json!(["at", "expected", "found"]));
    assert_eq!(schema["additionalProperties"], json!(false));
    let properties = &schema["properties"];
    assert_eq!(
        properties["at"],
        json!({"type": "string", "pattern": "^(/([^~/]|~[01])*)*$", "description": properties["at"]["description"]})
    );
    assert_eq!(properties["expected"]["type"], json!("string"));
    let found = properties["found"]["$ref"].as_str().unwrap_or_default();
    let defined = schema.pointer(&found.replacen('#', "", 1)).cloned();
    let words: Vec<Value> = [
        "null", "boolean", "number", "string", "array", "object", "missing",
    ]
    .into_iter()
    .map(Value::from)
    .collect();
    let stated: Option<Vec<Value>> = defined
        .as_ref()
        .and_then(|defined| defined["oneOf"].as_array())
        .map(|words| words.iter().map(|word| word["const"].clone()).collect());
    assert_eq!(stated, Some(words));
}
