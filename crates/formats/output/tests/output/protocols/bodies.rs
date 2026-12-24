// SPDX-License-Identifier: Apache-2.0
//! The worker's three bodies against the published schema of its calls: what each body's reader takes is what its definition takes, by the reader alone, with no schema judging the body before it.

use graphs::One;
use kinegraph_runs::{Beat, Settle, Take};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::planting::as_list;
use crate::schemas::{complaints_of_at, schema_at, with};
use crate::values::written;
use crate::version_texts::{ones, others};
use crate::worker::planted_bodies;
use crate::worker_values as calls;

/// The published schema of the worker's calls.
const WORKER: &str = "contracts/schemas/worker.v1.json";

/// Returns whether the definition `name` of the published schema, read alone beside the definitions that it names, takes `value`.
///
/// # Panics
///
/// Where the schema cannot be read, so that a schema that is not there is never taken for one that refuses.
fn takes(name: &str, value: &Value) -> bool {
    let complaints = complaints_of_at(WORKER, name, value);
    assert!(complaints.is_ok(), "{complaints:?}");
    complaints == Ok(Vec::new())
}

/// Returns whether serde reads `value` as a `T`.
fn reads<T: DeserializeOwned>(value: &Value) -> bool {
    serde_json::from_value::<T>(value.clone()).is_ok()
}

/// How a body's reader is asked whether it reads a value.
type Reader = fn(&Value) -> bool;

/// Returns the reader of the body that the definition `name` states.
fn reader(name: &str) -> Option<Reader> {
    match name {
        "Take" => Some(reads::<Take>),
        "Beat" => Some(reads::<Beat>),
        "Settle" => Some(reads::<Settle>),
        _ => None,
    }
}

/// Returns each object in `value`, from `at` down, that the schema `node` closes with `additionalProperties` stated `false`, by the definition that closes it and its pointer. A `$ref` to one of `definitions` is followed; of an `anyOf`, each case that names a definition which takes the value is walked; a member and an item are walked where the schema states them. `named` is the definition that `node` stands in.
fn closed(
    definitions: &Value,
    node: &Value,
    named: &str,
    value: &Value,
    at: &str,
) -> Vec<(String, String)> {
    let mut found = Vec::new();
    if let Some(name) = node["$ref"]
        .as_str()
        .and_then(|to| to.strip_prefix("#/$defs/"))
    {
        found.extend(closed(definitions, &definitions[name], name, value, at));
    }
    for case in node["anyOf"].as_array().into_iter().flatten() {
        let name = case["$ref"]
            .as_str()
            .and_then(|to| to.strip_prefix("#/$defs/"));
        if name.is_some_and(|name| takes(name, value)) {
            found.extend(closed(definitions, case, named, value, at));
        }
    }
    if let Value::Object(members) = value {
        if node["additionalProperties"] == false {
            found.push((named.to_owned(), at.to_owned()));
        }
        for (member, held) in members {
            if let Some(stated) = node["properties"].get(member) {
                let at = format!("{at}/{member}");
                found.extend(closed(definitions, stated, named, held, &at));
            }
        }
    }
    if let (Some(items), Value::Array(held)) = (node.get("items"), value) {
        for (index, item) in held.iter().enumerate() {
            let at = format!("{at}/{index}");
            found.extend(closed(definitions, items, named, item, &at));
        }
    }
    found
}

/// Returns the bodies that the definitions take, each by the definition that states it: what the types write, and the version and the attempt's number written with a zero fraction, and a result of null.
fn examples() -> Vec<(&'static str, Value)> {
    let beat = written(&calls::beat());
    let [result, bare, full] = calls::settles().map(|settle| written(&settle));
    vec![
        ("Take", written(&calls::bare_take())),
        ("Take", written(&calls::take())),
        (
            "Take",
            with(&written(&calls::take()), "", "protocol", Some(json!(1.0))),
        ),
        ("Beat", beat.clone()),
        ("Beat", with(&beat, "", "attempt", Some(json!(1.0)))),
        ("Settle", result.clone()),
        ("Settle", bare),
        ("Settle", full),
        ("Settle", with(&result, "", "attempt", Some(json!(1.0)))),
        ("Settle", with(&result, "", "result", Some(Value::Null))),
    ]
}

/// A member more at each object that a body's definition closes is refused by the body's reader, and each example that the definition takes is read.
///
/// Scenario: each example of `take`, `beat` and `settle` is walked against its published definition, which finds an object closed where its schema states `additionalProperties` `false`, as each of the five is closed; at each object that the definition closes, a member `note` is planted, one object at a time, and the body is judged by the definition and read by its reader.
///
/// Expected behavior:
/// - each example passes its definition, and its reader reads it;
/// - the walk finds the body of each call closed, a `settle` with a result and one with a failure each by its own definition, and the failure inside the latter;
/// - each body with a member more is refused by its definition and by its reader.
#[test]
fn a_member_more_at_each_closed_object_is_refused_by_the_reader() {
    let definitions = schema_at(WORKER).unwrap()["$defs"].clone();
    let mut walked = Vec::new();
    for (name, example) in examples() {
        let read = reader(name).unwrap_or(|_| false);
        assert!(takes(name, &example), "{name}: {example}");
        assert!(read(&example), "{name}: {example}");
        let body = json!({"$ref": format!("#/$defs/{name}")});
        for (closing, at) in closed(&definitions, &body, name, &example, "") {
            let more = with(&example, &at, "note", Some(json!("one more")));
            assert!(!takes(name, &more), "{name}: {more}");
            assert!(!read(&more), "{name}: {more}");
            walked.push(format!("{closing}{at}"));
        }
    }
    walked.sort();
    walked.dedup();

    let cases = [
        "Beat",
        "Failure/failure",
        "SettleFailure",
        "SettleResult",
        "Take",
    ];
    assert_eq!(walked, cases);
}

/// A body's reader refuses what its definition refuses, by itself.
///
/// Scenario: the bodies that the schema's own test plants with one fault each are read by their readers, beside more that are planted here: a protocol of `"1"` and of 1.5, an attempt of 1.5, a kind that is a number, a failure's error type and its details in another form, and each body written as the list of its members' values.
///
/// Expected behavior:
/// - the definition refuses each, and so does the body's reader.
#[test]
fn a_reader_refuses_what_its_definition_refuses() {
    let beat = written(&calls::beat());
    let take = written(&calls::take());
    let [result, _, full] = calls::settles().map(|settle| written(&settle));
    let mut refused = planted_bodies();
    refused.extend([
        ("Take", with(&take, "", "protocol", Some(json!("1")))),
        ("Take", with(&take, "", "protocol", Some(json!(1.5)))),
        ("Take", with(&take, "/kinds", "0", Some(json!(1)))),
        ("Take", as_list(&take)),
        ("Beat", with(&beat, "", "attempt", Some(json!(1.5)))),
        ("Beat", as_list(&beat)),
        (
            "Settle",
            with(&full, "/failure", "type", Some(json!("busy"))),
        ),
        (
            "Settle",
            with(&full, "/failure", "details", Some(json!([]))),
        ),
        (
            "Settle",
            with(&full, "", "failure", Some(as_list(&full["failure"]))),
        ),
        ("Settle", as_list(&result)),
    ]);

    for (name, body) in refused {
        let read = reader(name).unwrap_or(|_| true);
        assert!(!takes(name, &body), "{name}: {body}");
        assert!(!read(&body), "{name}: {body}");
    }
}

/// The version that a body states is read as its schema states it: an integer that is 1, `1.0` among its forms (types §2.6).
///
/// Scenario: the schema that `take`'s `protocol` states, and `One`'s reader, are given each form of 1 and values that are no version 1.
///
/// Expected behavior:
/// - each form of 1 passes the schema and is read;
/// - each other value is refused by the schema and by the reader.
#[test]
fn the_version_is_read_as_its_schema_states_it() {
    let schema = schema_at(WORKER).unwrap()["$defs"]["Take"]["properties"]["protocol"].clone();
    let validator = jsonschema::validator_for(&schema).unwrap();

    for (text, taken) in ones()
        .map(|text| (text, true))
        .into_iter()
        .chain(others().map(|text| (text, false)))
    {
        let value: Value = serde_json::from_str(text).unwrap();
        assert_eq!(validator.is_valid(&value), taken, "{text}");
        assert_eq!(reads::<One>(&value), taken, "{text}");
    }
}
