// SPDX-License-Identifier: Apache-2.0
//! Files planted with a value of a form that its field does not take: a schema that is not an object, a number where a text or a name is, a list of another kind, a predicate in an expression's place.

use serde_json::{Value, json};

use super::documents::document;
use super::manifests::{effect, process, trigger};
use super::passed;
use crate::schemas::File;

/// The schemas refuse a value of a form that its field does not take: a schema that is no object, a list of another kind, an expression where a predicate must be.
///
/// Scenario: a document and manifests of each shape that pass are planted, one at a time, with `true` where a schema is held, a list of numbers where texts are, an `and` of expressions, and an `in` whose value is no list.
///
/// Expected behavior:
/// - each of the files is refused.
#[test]
fn a_value_of_another_form_is_refused() {
    let document_cases = [
        (
            "an input schema that is `true`",
            "",
            "input_schema",
            json!(true),
        ),
        (
            "error types that are numbers",
            "/nodes/1/retry",
            "non_retryable_error_types",
            json!([1]),
        ),
        (
            "an `and` of expressions",
            "/nodes/1",
            "when",
            json!({"op": "and", "conditions": [{"$expr": "a"}, {"$expr": "b"}]}),
        ),
        (
            "an `in` whose value is no list",
            "/nodes/1",
            "when",
            json!({"op": "in", "subject": "input.a", "value": 1}),
        ),
    ];
    let effect_cases = [
        ("a config that is `true`", "", "config", json!(true)),
        (
            "a port's schema that is `true`",
            "/ports/main",
            "schema",
            json!(true),
        ),
    ];
    let process_cases = [
        (
            "a port's schema that is `true`",
            "/ports/picked",
            "schema",
            json!(true),
        ),
        ("a state that is `true`", "", "state", json!(true)),
        (
            "a message's schema that is `true`",
            "",
            "messages",
            json!({"pick": true}),
        ),
        (
            "a schema of the nodes' ports that is `true`",
            "",
            "node_ports",
            json!({"stated_by": "ports", "schema": true}),
        ),
    ];
    let trigger_cases = [("an event that is `true`", "", "event", json!(true))];

    assert_eq!(
        passed(File::Document, &document(), &document_cases),
        Ok(Vec::new())
    );
    assert_eq!(
        passed(File::Manifest, &effect(), &effect_cases),
        Ok(Vec::new())
    );
    assert_eq!(
        passed(File::Manifest, &process(), &process_cases),
        Ok(Vec::new())
    );
    assert_eq!(
        passed(File::Manifest, &trigger(), &trigger_cases),
        Ok(Vec::new())
    );
}

/// A document's schema refuses a field of the top, a node or an edge that holds a value of a form the document page does not give it.
///
/// Scenario: a document that passes is planted, one at a time, with a number where a text or a name is, a list where an object is, and a number where a guard is.
///
/// Expected behavior:
/// - each of the documents is refused.
#[test]
fn a_document_field_of_another_form_is_refused() {
    let cases = [
        (
            "a description that is a number",
            "",
            "description",
            json!(1),
        ),
        (
            "a node's description that is a number",
            "/nodes/1",
            "description",
            json!(1),
        ),
        (
            "a node's configuration that is a list",
            "/nodes/1",
            "with",
            json!([1]),
        ),
        (
            "an edge's node that it leaves that is a number",
            "/edges/0",
            "from",
            json!(1),
        ),
        (
            "an edge's node that it reaches that is a number",
            "/edges/0",
            "to",
            json!(1),
        ),
        (
            "an edge's guard that is a number",
            "/edges/0",
            "when",
            json!(1),
        ),
    ];
    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema refuses a field of a message edge or a predicate that holds a value of a form the document page does not give it.
///
/// Scenario: a document that passes is planted, one at a time, with a number where a message edge's name or guard is, a number where an `and`'s conditions are, an expression under a `not`, and a number where a text is compared.
///
/// Expected behavior:
/// - each of the documents is refused.
#[test]
fn a_message_edge_or_predicate_field_of_another_form_is_refused() {
    let cases = [
        (
            "a message edge's id that is a number",
            "/messages/0",
            "id",
            json!(1),
        ),
        (
            "a message edge's node that it leaves that is a number",
            "/messages/0",
            "from",
            json!(1),
        ),
        (
            "a message edge's port that is a number",
            "/messages/0",
            "port",
            json!(1),
        ),
        (
            "a message edge's node that it reaches that is a number",
            "/messages/0",
            "to",
            json!(1),
        ),
        (
            "a message edge's receive that is a number",
            "/messages/0",
            "receive",
            json!(1),
        ),
        (
            "a message edge's guard that is a number",
            "/messages/0",
            "when",
            json!(1),
        ),
        (
            "an `and` whose conditions are a number",
            "/nodes/1",
            "when",
            json!({"op": "and", "conditions": 1}),
        ),
        (
            "a `not` of an expression",
            "/nodes/1",
            "when",
            json!({"op": "not", "condition": {"$expr": "a"}}),
        ),
        (
            "a `starts_with` whose value is a number",
            "/nodes/1",
            "when",
            json!({"op": "starts_with", "subject": "input.a", "value": 1}),
        ),
    ];
    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema refuses a predicate of each form whose subject is no text.
///
/// Scenario: a document that passes is planted, one at a time, with a predicate of each form whose subject is a number.
///
/// Expected behavior:
/// - each of the documents is refused.
#[test]
fn a_predicate_whose_subject_is_no_text_is_refused() {
    let mut subjects = Vec::new();
    for (op, value) in [
        ("equals", json!(1)),
        ("greater_than", json!(1)),
        ("in", json!([1])),
        ("contains", json!("a")),
        ("starts_with", json!("a")),
        ("matches", json!("^a")),
        ("exists", Value::Null),
    ] {
        let mut predicate = json!({"op": op, "subject": 1});
        if !value.is_null() {
            predicate["value"] = value;
        }
        subjects.push((op, predicate));
    }
    let subjects: Vec<(&str, &str, &str, Value)> = subjects
        .into_iter()
        .map(|(op, predicate)| (op, "/nodes/1", "when", predicate))
        .collect();

    assert_eq!(
        passed(File::Document, &document(), &subjects),
        Ok(Vec::new())
    );
}

/// A manifest's schema refuses, in each shape, a field of its head that holds a value of a form the manifest page does not give it.
///
/// Scenario: manifests of each shape that pass are planted, one at a time, with a text where the format's version is, a number where a kind, a version or a description is, `true` where the config is, and a word the page does not give where the connection is.
///
/// Expected behavior:
/// - each of the manifests is refused.
#[test]
fn a_manifest_head_of_another_form_is_refused() {
    let heads = [
        ("the format's version as a text", "", "manifest", json!("1")),
        ("a kind that is a number", "", "kind", json!(1)),
        ("a version that is a number", "", "version", json!(1)),
        (
            "a description that is a number",
            "",
            "description",
            json!(1),
        ),
        ("a config that is `true`", "", "config", json!(true)),
        (
            "a connection that the page does not give",
            "",
            "connection",
            json!("always"),
        ),
    ];

    for base in [effect(), process(), trigger()] {
        assert_eq!(passed(File::Manifest, &base, &heads), Ok(Vec::new()));
    }
}

/// A manifest's schema refuses a field of an effect or a process that holds a value of a form the manifest page does not give it.
///
/// Scenario: an effect and a process that pass are planted, one at a time, with a number where a retry, a list or a name is, an example of another form, and a word where a port's `closes` is.
///
/// Expected behavior:
/// - each of the manifests is refused.
#[test]
fn a_manifest_field_of_another_form_is_refused() {
    let effect_cases = [
        ("a retry that is a number", "", "retry", json!(1)),
        (
            "an example whose configuration is `true`",
            "",
            "examples",
            json!([{"with": true, "port": "main", "output": {}}]),
        ),
        (
            "an example whose port is a number",
            "",
            "examples",
            json!([{"with": {}, "port": 1, "output": {}}]),
        ),
    ];
    let process_cases = [
        ("messages that are a number", "", "messages", json!(1)),
        ("a retry that is a number", "", "retry", json!(1)),
        ("examples that are a number", "", "examples", json!(1)),
        ("an example that is a number", "", "examples", json!([1])),
        (
            "a port that closes `yes`",
            "/ports/picked",
            "closes",
            json!("yes"),
        ),
        (
            "the nodes' ports stated by a number",
            "",
            "node_ports",
            json!({"stated_by": 1, "schema": {}}),
        ),
    ];

    assert_eq!(
        passed(File::Manifest, &effect(), &effect_cases),
        Ok(Vec::new())
    );
    assert_eq!(
        passed(File::Manifest, &process(), &process_cases),
        Ok(Vec::new())
    );
}
