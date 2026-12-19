// SPDX-License-Identifier: Apache-2.0
//! Files planted with one fault each, against the schemas that must refuse them.

use serde_json::{Value, json};

use crate::schemas::File;

/// A document that passes, which each case plants with one fault.
fn document() -> Value {
    json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "refund", "kind": "shop.refund@1", "retry": {"attempts": 3},
             "when": {"$expr": "input.cents > 0"}, "with": {"order_id": {"$expr": "input.order_id"}}}
        ],
        "edges": [{"from": "start", "to": "refund"}],
        "messages": [{"id": "ask", "from": "start", "to": "refund", "receive": "pick"}]
    })
}

/// A manifest of an effect that passes.
fn effect() -> Value {
    json!({
        "manifest": 1, "kind": "shop.refund", "version": "1", "shape": "effect",
        "description": "Refund an order.", "config": {"type": "object"},
        "ports": {"main": {"schema": {"type": "object"}}}
    })
}

/// A manifest of a process that passes.
fn process() -> Value {
    json!({
        "manifest": 1, "kind": "shop.pick", "version": "1", "shape": "process",
        "description": "Wait for a pick.", "config": {"type": "object"},
        "ports": {"picked": {"closes": true, "schema": {"type": "object"}}},
        "state": {"type": "object"}
    })
}

/// A manifest of a kind of event that passes.
fn trigger() -> Value {
    json!({
        "manifest": 1, "kind": "tickets.ticket_opened", "version": "3", "shape": "trigger",
        "description": "A ticket was opened.", "config": {"type": "object"}, "event": {"type": "object"}
    })
}

/// Returns `value` with `new` at the key `key` of the object at `pointer`, or none where no object is there.
fn planted(mut value: Value, pointer: &str, key: &str, new: Value) -> Option<Value> {
    value
        .pointer_mut(pointer)?
        .as_object_mut()?
        .insert(key.to_owned(), new);
    Some(value)
}

/// Returns each case's fault that its schema did not refuse: `base` with that one fault planted, which should not pass.
///
/// A case whose fault cannot be planted is returned too, since nothing was refused.
fn passed(
    file: File,
    base: &Value,
    cases: &[(&str, &str, &str, Value)],
) -> Result<Vec<String>, String> {
    let mut passed = Vec::new();
    for (fault, pointer, key, new) in cases {
        match planted(base.clone(), pointer, key, new.clone()) {
            Some(value) if !file.complaints(&value)?.is_empty() => {}
            Some(_) => passed.push((*fault).to_owned()),
            None => passed.push(format!("{fault}, which could not be planted")),
        }
    }
    Ok(passed)
}

/// A document's schema refuses each field at its top, on an edge and on a message edge that the document page does not allow.
///
/// Scenario: a document that passes is planted with one fault at a time, at its top, on an edge and on a message edge.
///
/// Expected behavior:
/// - the document without a fault passes;
/// - each of the planted documents is refused, among them names that a single hyphen does not join and an input schema that is no object.
#[test]
fn a_document_with_a_fault_at_its_top_is_refused() {
    let cases = [
        (
            "a field that the document does not take",
            "",
            "notes",
            json!("x"),
        ),
        ("another version of the format", "", "kinegraph", json!(2)),
        (
            "a name with an upper-case letter",
            "",
            "name",
            json!("Refunds"),
        ),
        (
            "a name with two hyphens together",
            "",
            "name",
            json!("refunds--late"),
        ),
        (
            "a name that opens with a hyphen",
            "",
            "name",
            json!("-refunds"),
        ),
        (
            "an input schema that is no object",
            "",
            "input_schema",
            json!(true),
        ),
        ("no node", "", "nodes", json!([])),
        (
            "an edge that enters no node",
            "",
            "edges",
            json!([{"from": "start"}]),
        ),
        (
            "an edge whose port is named as no node's id is",
            "",
            "edges",
            json!([{"from": "start", "port": "x.y", "to": "refund"}]),
        ),
        (
            "a message edge with no receive",
            "",
            "messages",
            json!([{"id": "ask", "from": "start", "to": "refund"}]),
        ),
    ];

    assert_eq!(File::Document.complaints(&document()), Ok(Vec::new()));
    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema refuses each field of a node that the document page does not allow.
///
/// Scenario: a document that passes is planted with one fault at a time on a node.
///
/// Expected behavior:
/// - each of the planted documents is refused, among them two that write `null` for a field that may be left out, one through each form in which a schema allows `null`.
#[test]
fn a_node_with_a_fault_is_refused() {
    let label = "a".repeat(121);
    let connection = "a".repeat(129);
    let cases = [
        (
            "a field that a node does not take",
            "/nodes/0",
            "notes",
            json!("x"),
        ),
        (
            "null for a text that may be left out",
            "/nodes/0",
            "label",
            Value::Null,
        ),
        (
            "null for a join that may be left out",
            "/nodes/1",
            "join",
            Value::Null,
        ),
        (
            "a label of 121 characters",
            "/nodes/0",
            "label",
            json!(label),
        ),
        ("an id with a space", "/nodes/0", "id", json!("a b")),
        (
            "a kind with no version",
            "/nodes/1",
            "kind",
            json!("shop.refund"),
        ),
        (
            "a namespace with an upper-case letter",
            "/nodes/1",
            "kind",
            json!("Shop.refund@1"),
        ),
        (
            "a join that is not one of the six",
            "/nodes/1",
            "join",
            json!("first"),
        ),
        (
            "an attempt's time of 0",
            "/nodes/1",
            "timeout_seconds",
            json!(0),
        ),
        ("an empty connection", "/nodes/1", "connection", json!("")),
        (
            "a connection of 129 characters",
            "/nodes/1",
            "connection",
            json!(connection),
        ),
    ];

    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema refuses each bound of a node's `retry` that the document page gives.
///
/// Scenario: a node's `retry`, which passes, is planted with one value at a time beyond its bound.
///
/// Expected behavior:
/// - each of the planted documents is refused, at both ends of the hold's window.
#[test]
fn a_retry_beyond_its_bounds_is_refused() {
    let cases = [
        ("no attempt", "/nodes/1/retry", "attempts", json!(0)),
        (
            "a first wait below 0",
            "/nodes/1/retry",
            "first_seconds",
            json!(-1),
        ),
        ("a factor below 1", "/nodes/1/retry", "factor", json!(0.5)),
        (
            "a hold shorter than a minute",
            "/nodes/1/retry",
            "hold_seconds",
            json!(59),
        ),
        (
            "a hold longer than 30 days",
            "/nodes/1/retry",
            "hold_seconds",
            json!(2_592_001),
        ),
    ];

    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema refuses each guard that the document page does not allow.
///
/// Scenario: a node's guard, which passes, is planted with one fault at a time, or replaced by a predicate with one.
///
/// Expected behavior:
/// - each of the planted documents is refused, among them an expression and a pattern one character past their bound.
#[test]
fn a_guard_with_a_fault_is_refused() {
    let long = "a".repeat(8193);
    let cases = [
        (
            "an expression and a predicate at once",
            "/nodes/1/when",
            "op",
            json!("exists"),
        ),
        (
            "a guard in another language",
            "/nodes/1/when",
            "lang",
            json!("python"),
        ),
        (
            "an expression of 8,193 characters",
            "/nodes/1/when",
            "$expr",
            json!(long),
        ),
        (
            "an `and` of one condition",
            "/nodes/1",
            "when",
            json!({"op": "and", "conditions": [{"op": "exists", "subject": "input.a"}]}),
        ),
        (
            "an operator that is not the predicate's",
            "/nodes/1",
            "when",
            json!({"op": "between", "subject": "input.a"}),
        ),
        (
            "a comparison against a boolean",
            "/nodes/1",
            "when",
            json!({"op": "greater_than", "subject": "input.a", "value": true}),
        ),
        (
            "a pattern of 8,193 characters",
            "/nodes/1",
            "when",
            json!({"op": "matches", "subject": "input.a", "value": long}),
        ),
    ];

    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// Asserts that `base` passes the manifest's schema, and that no case of it does.
fn assert_manifest_refuses(base: &Value, cases: &[(&str, &str, &str, Value)]) {
    assert_eq!(File::Manifest.complaints(base), Ok(Vec::new()));
    assert_eq!(passed(File::Manifest, base, cases), Ok(Vec::new()));
}

/// A manifest's schema refuses what an effect does not take, and each field and form that the manifest page does not allow.
///
/// Scenario: a manifest of an effect that passes is planted with one fault at a time.
///
/// Expected behavior:
/// - the manifest without a fault passes;
/// - each of the planted manifests is refused, among them one that keeps a state, one whose port closes, and one whose config schema is no object.
#[test]
fn an_effect_with_a_fault_is_refused() {
    let version = "1".repeat(65);
    let cases = [
        ("another version of the format", "", "manifest", json!(2)),
        (
            "a shape that is not one of the three",
            "",
            "shape",
            json!("pure"),
        ),
        ("a version of 65 characters", "", "version", json!(version)),
        (
            "a connection that is neither",
            "",
            "connection",
            json!("always"),
        ),
        (
            "an effect that keeps a state",
            "",
            "state",
            json!({"type": "object"}),
        ),
        (
            "an effect that names a runner",
            "",
            "runner",
            json!("temporal"),
        ),
        (
            "an effect that states another port",
            "/ports",
            "done",
            json!({"schema": {}}),
        ),
        (
            "an effect's port that closes",
            "/ports/main",
            "closes",
            json!(true),
        ),
        (
            "a config schema that is no object",
            "",
            "config",
            json!(true),
        ),
    ];

    assert_manifest_refuses(&effect(), &cases);
}

/// A manifest's schema refuses each field and form of a process that the manifest page does not allow.
///
/// Scenario: a manifest of a process that passes is planted with one fault at a time.
///
/// Expected behavior:
/// - the manifest without a fault passes;
/// - each of the planted manifests is refused.
#[test]
fn a_process_with_a_fault_is_refused() {
    let cases = [
        (
            "a runner that is not Temporal",
            "",
            "runner",
            json!("local"),
        ),
        ("a port whose cap is 0", "/ports/picked", "cap", json!(0)),
        (
            "a field that a port does not take",
            "/ports/picked",
            "kind",
            json!("x"),
        ),
        (
            "a port named as no node's id is",
            "/ports",
            "picked up!",
            json!({"closes": true, "schema": {}}),
        ),
    ];

    assert_manifest_refuses(&process(), &cases);
}

/// A manifest's schema refuses what a trigger does not take.
///
/// Scenario: a manifest of a kind of event that passes is planted with one fault at a time.
///
/// Expected behavior:
/// - the manifest without a fault passes;
/// - each of the planted manifests is refused.
#[test]
fn a_trigger_with_a_fault_is_refused() {
    let cases = [
        (
            "a kind with no namespace",
            "",
            "kind",
            json!("ticket_opened"),
        ),
        (
            "a trigger that is tried again",
            "",
            "retry",
            json!({"attempts": 2}),
        ),
        (
            "a trigger that states a port",
            "",
            "ports",
            json!({"main": {"schema": {}}}),
        ),
    ];

    assert_manifest_refuses(&trigger(), &cases);
}

/// A lock file's schema refuses another version, and a kind that is no manifest.
///
/// Scenario: a lock file of one manifest that passes is planted with one fault at a time.
///
/// Expected behavior:
/// - the lock file without a fault passes;
/// - each of the planted lock files is refused.
#[test]
fn a_lock_file_with_a_fault_is_refused() {
    let base = json!({"lock": 1, "kinds": [effect()]});
    let cases = [
        ("another version of the format", "", "lock", json!(2)),
        (
            "a kind that is no manifest",
            "",
            "kinds",
            json!([{"kind": "shop.refund"}]),
        ),
        (
            "a field that the lock file does not take",
            "",
            "digest",
            json!("x"),
        ),
    ];

    assert_eq!(File::Lock.complaints(&base).unwrap(), Vec::<String>::new());
    assert_eq!(
        passed(File::Lock, &base, &cases).unwrap(),
        Vec::<String>::new()
    );
}
