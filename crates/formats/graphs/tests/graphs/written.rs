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

/// A document with every field given writes each field by the name that the document page gives it.
///
/// Scenario: a document with every field given, two nodes with every field given using each error policy, each end of attempts and each language, a node of each other join, an edge and a message edge with every field given, is written as JSON.
///
/// Expected behavior:
/// - the JSON holds every field by its page's name, and each closed set's value as the page writes it.
#[test]
fn a_document_with_every_field_given_writes_each_by_its_name() {
    let retry = |exhausted: &str| json!({"attempts": 3, "first_seconds": 2.0, "factor": 2.0, "non_retryable_error_types": ["Timeout"], "exhausted": exhausted, "hold_seconds": 3600});
    let full = |id: &str, lang: &str, on_error: &str, exhausted: &str| {
        json!({
            "id": id, "kind": "shop.refund@1", "label": "A step", "description": "What the step does.",
            "join": "all_success", "when": {"$expr": "input.cents > 0", "lang": lang}, "on_error": on_error,
            "retry": retry(exhausted), "timeout_seconds": 30, "connection": "shop",
            "with": {"order_id": {"$expr": "input.order_id"}}
        })
    };
    let join = |id: &str, join: &str| json!({"id": id, "kind": "transform@1", "join": join});

    assert_eq!(
        written(&values::full_document()),
        json!({
            "kinegraph": 1, "name": "refunds", "description": "Refund an order.", "input_schema": {"type": "object"},
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                full("refund", "jsonata", "fail_run", "fail"),
                full("remind", "cel", "continue", "hold"),
                join("j1", "none_failed_min_one_success"), join("j2", "all_done"), join("j3", "any_success"),
                join("j4", "any_failed"), join("j5", "all_failed")
            ],
            "edges": [{"from": "start", "port": "main", "to": "refund", "when": {"op": "greater_than", "subject": "input.a", "value": "b"}}],
            "messages": [{"id": "note", "from": "refund", "port": "main", "to": "remind", "receive": "note",
                          "payload": {"$expr": "input.a"}, "when": {"op": "exists", "subject": "input.a"}}],
            "output": {"refund": {"$expr": "steps.refund.output"}}
        })
    );
}

/// A manifest of each shape with every field given writes each field by the name that the manifest page gives it.
///
/// Scenario: an effect, a process that keeps a state, a mounted process and a trigger, with every field given between them and each value of each closed set, are written as JSON.
///
/// Expected behavior:
/// - each JSON holds its shape and every field by its page's name, and each closed set's value as the page writes it.
#[test]
fn a_manifest_with_every_field_given_writes_each_by_its_name() {
    let retry = json!({"attempts": 3, "first_seconds": 2.0, "factor": 2.0, "non_retryable_error_types": ["Timeout"]});
    let examples = json!([{"with": {}, "port": "main", "output": {}}]);
    let ports = json!({"noted": {"schema": {}, "closes": false, "cap": 5}, "picked": {"schema": {}, "closes": true}});
    let process = |kept: bool| {
        let mut process = json!({
            "shape": "process", "manifest": 1, "kind": "shop.pick", "version": "1", "description": "Pick an order.",
            "config": {}, "ports": ports, "messages": {"pick": {}}, "retry": retry, "timeout_seconds": 3600,
            "connection": if kept { "required" } else { "optional" }, "examples": examples
        });
        let more = if kept {
            json!({"state": {}})
        } else {
            json!({"runner": "temporal", "node_ports": {"stated_by": "ports", "schema": {}}})
        };
        if let (Some(process), Some(more)) = (process.as_object_mut(), more.as_object()) {
            process.extend(more.clone());
        }
        process
    };
    let [effect, kept, mounted, trigger] =
        values::full_manifests().map(|manifest| written(&manifest));

    assert_eq!(
        effect,
        json!({
            "shape": "effect", "manifest": 1, "kind": "shop.refund", "version": "1", "description": "Refund an order.",
            "config": {}, "ports": {"main": {"schema": {}}}, "retry": retry, "timeout_seconds": 60,
            "connection": "required", "examples": examples
        })
    );
    assert_eq!(kept, process(true));
    assert_eq!(mounted, process(false));
    assert_eq!(
        trigger,
        json!({
            "shape": "trigger", "manifest": 1, "kind": "tickets.opened", "version": "1",
            "description": "A ticket was opened.", "config": {}, "event": {}, "connection": "required"
        })
    );
}
