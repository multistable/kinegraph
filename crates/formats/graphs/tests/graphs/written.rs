// SPDX-License-Identifier: Apache-2.0
//! What the types write: the JSON of a file, with what is not given left out.

use kinegraph_graphs::{LockFile, One};
use serde_json::{Value, json};

use crate::values;

/// A document that the types write leaves out what is not given.
///
/// Scenario: a document of one trigger, with every field that may be left out left out, is written as JSON.
///
/// Expected behavior:
/// - the JSON holds the version as `1`, the name and the node, and nothing else.
#[test]
fn a_document_that_the_types_write_leaves_out_what_is_not_given() {
    let document = values::bare_document();

    let written = serde_json::to_value(&document).unwrap();

    assert_eq!(
        written,
        json!({"kinegraph": 1, "name": "refunds", "nodes": [{"id": "start", "kind": "on_start@1"}]})
    );
}

/// A manifest that the types write says its shape, alone and in a lock file.
///
/// Scenario: a manifest of an effect is written as JSON, alone and as the one kind of a lock file.
///
/// Expected behavior:
/// - the manifest holds `shape` as `effect`, the version of its format as `1`, and what was given, and nothing else;
/// - the lock file holds `lock` as `1` and the manifest as its one kind.
#[test]
fn a_manifest_that_the_types_write_says_its_shape() {
    let manifest = values::bare_effect();
    let lock = LockFile {
        lock: One,
        kinds: vec![manifest.clone()],
    };

    let written = serde_json::to_value(&manifest).unwrap();

    assert_eq!(
        written,
        json!({
            "shape": "effect", "manifest": 1, "kind": "shop.refund", "version": "1",
            "description": "Refund an order.", "config": {}, "ports": {"main": {"schema": {}}}
        })
    );
    assert_eq!(
        serde_json::to_value(&lock).unwrap(),
        json!({"lock": 1, "kinds": [written]})
    );
}

/// Returns what a value writes as JSON.
fn written<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// A document of every depth that the types write leaves out, at each depth, what is not given.
///
/// Scenario: a document with a node that holds a retry and an expression, a node whose guard is a predicate of each form, an edge and a message edge, each with every field that may be left out left out, is written as JSON.
///
/// Expected behavior:
/// - the retry is an empty object, the expression holds `$expr` alone, each predicate holds `op` and its own fields, and the edge and the message edge hold their required fields alone.
#[test]
fn a_document_of_every_depth_leaves_out_what_is_not_given() {
    let subject = "input.a";

    assert_eq!(
        written(&values::document()),
        json!({
            "kinegraph": 1, "name": "refunds",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "refund", "kind": "shop.refund@1", "when": {"$expr": "input.cents > 0"}, "retry": {}},
                {"id": "check", "kind": "transform@1", "when": {"op": "and", "conditions": [
                    {"op": "equals", "subject": subject, "value": true},
                    {"op": "greater_than", "subject": subject, "value": 1},
                    {"op": "in", "subject": subject, "value": ["a"]},
                    {"op": "contains", "subject": subject, "value": "a"},
                    {"op": "starts_with", "subject": subject, "value": "a"},
                    {"op": "matches", "subject": subject, "value": "^a"},
                    {"op": "not", "condition": {"op": "exists", "subject": subject}}
                ]}}
            ],
            "edges": [{"from": "start", "to": "refund"}],
            "messages": [{"id": "note", "from": "refund", "to": "check", "receive": "note"}]
        })
    );
}

/// A manifest of each shape that the types write leaves out what is not given.
///
/// Scenario: an effect with an example, a process that keeps a state, a process mounted under a runner, and a trigger, each with every other field that may be left out left out, are written as JSON.
///
/// Expected behavior:
/// - each holds its shape, the version of its format, and what was given, and nothing else.
#[test]
fn a_manifest_of_each_shape_leaves_out_what_is_not_given() {
    let head = |shape: &str, kind: &str, description: &str| json!({"shape": shape, "manifest": 1, "kind": kind, "version": "1", "description": description, "config": {}});
    let with = |mut value: Value, more: Value| {
        value
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        value
    };
    let [kept, mounted] = values::processes();
    let ports = json!({"ports": {"picked": {"schema": {}}}});

    assert_eq!(
        written(&values::effect()),
        with(
            head("effect", "shop.refund", "Refund an order."),
            json!({"ports": {"main": {"schema": {}}}, "examples": [{"with": {}, "port": "main", "output": {}}]})
        )
    );
    assert_eq!(
        written(&kept),
        with(
            with(
                head("process", "shop.pick", "Pick an order."),
                ports.clone()
            ),
            json!({"state": {}})
        )
    );
    assert_eq!(
        written(&mounted),
        with(
            with(head("process", "shop.pick", "Pick an order."), ports),
            json!({
                "node_ports": {"stated_by": "ports", "schema": {}}, "runner": "temporal",
                "timeout_seconds": 86_400, "connection": "optional"
            })
        )
    );
    assert_eq!(
        written(&values::trigger()),
        with(
            head("trigger", "tickets.opened", "A ticket was opened."),
            json!({"event": {}})
        )
    );
}
