// SPDX-License-Identifier: Apache-2.0
//! What the schema of the worker's calls states of a value that a type of its own holds: a job's key, a run's id, a tag and an instant, each stated once and named where a call holds it. And the schema that a violation and the details of what was not found state of themselves.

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

/// Returns the words of the definition that a member of a schema names, in the order in which the schema states them, or none where the member names no definition of words.
fn words(schema: &Value, member: &str) -> Option<Vec<Value>> {
    let named = refers(schema, "", member)?.as_str()?;
    let stated = schema.pointer(&named.replacen('#', "", 1))?["oneOf"].as_array()?;
    Some(stated.iter().map(|word| word["const"].clone()).collect())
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
    let seven = [
        "null", "boolean", "number", "string", "array", "object", "missing",
    ];
    assert_eq!(
        words(&schema, "found"),
        Some(seven.map(Value::from).to_vec())
    );
}

/// The schema of the details of each error type that says what was not found is the one that its type states (errors §3.1).
///
/// Scenario: `SecretNotFound::schema` and `ConnectionNotFound::schema` are read.
///
/// Expected behavior:
/// - a secret's requires `name` and `what`, and takes no other member; `name` is a string, and `what` names a definition of the words `folder`, `space`, `file` and `text`;
/// - a connection's requires `name`, a string, and takes no other member.
#[test]
fn the_details_of_what_was_not_found_have_the_schema_that_their_type_states() {
    let secret = kinegraph_runs::SecretNotFound::schema();
    assert_eq!(secret["required"], json!(["name", "what"]));
    assert_eq!(secret["additionalProperties"], json!(false));
    assert_eq!(secret["properties"]["name"]["type"], json!("string"));
    let four = ["folder", "space", "file", "text"];
    assert_eq!(words(&secret, "what"), Some(four.map(Value::from).to_vec()));
    let connection = kinegraph_runs::ConnectionNotFound::schema();
    assert_eq!(connection["required"], json!(["name"]));
    assert_eq!(connection["additionalProperties"], json!(false));
    assert_eq!(connection["properties"]["name"]["type"], json!("string"));
}

/// The details that errors §3.1 states for its type are given for each error of an attempt, a type whose last column is not empty, and for no other error type (errors §3.1, §4).
///
/// Scenario: every error type that the engine makes is asked for the details of the error of an attempt.
///
/// Expected behavior:
/// - `secret.not_found` gives `SecretNotFound`'s schema, and `connection.not_found` `ConnectionNotFound`'s;
/// - `config.violated`, `result.violated` and `failure.violated` give `Violation`'s;
/// - every other type gives none: the six other errors of an attempt, which state no details, and each type of §3.1 whose last column is empty, or of §3.2 to §3.4, though the page may state details for it.
#[test]
fn each_error_of_an_attempt_gives_the_details_stated_for_its_type() {
    use graphs::EngineErrorType;
    use kinegraph_runs::{ConnectionNotFound, SecretNotFound, Violation, attempt_error_details};
    for engine_type in EngineErrorType::ALL {
        let expected = match engine_type.to_string().as_str() {
            "secret.not_found" => Some(SecretNotFound::schema()),
            "connection.not_found" => Some(ConnectionNotFound::schema()),
            "config.violated" | "result.violated" | "failure.violated" => Some(Violation::schema()),
            _ => None,
        };
        assert_eq!(
            attempt_error_details(engine_type),
            expected,
            "{engine_type}"
        );
    }
}
