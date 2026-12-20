// SPDX-License-Identifier: Apache-2.0
//! Right values planted one at a time, against the schemas that must take them: each form of a guard, each value of a closed set, and a value at each end of each bound.
//!
//! A schema that refuses what its page allows fails one of these, as one that takes a fault fails a test of its siblings.

use serde_json::{Value, json};

use super::documents::document;
use super::manifests::{effect, process, trigger};
use super::{planted, refused};
use crate::schemas::File;

/// A document's schema takes a guard in each form that the document page gives, each operator and both languages.
///
/// Scenario: a document that passes is given, as its node's guard, each operator of a predicate in turn, and an expression in each language.
///
/// Expected behavior:
/// - every one of the documents passes.
#[test]
fn a_guard_in_each_form_passes() {
    let a = json!({"op": "exists", "subject": "input.a"});
    let mut guards = vec![
        json!({"$expr": "input.cents > 0", "lang": "jsonata"}),
        json!({"$expr": "input.cents > 0", "lang": "cel"}),
        json!({"op": "and", "conditions": [a, a]}),
        json!({"op": "or", "conditions": [a, a]}),
        json!({"op": "not", "condition": a}),
    ];
    let valued = [
        ("equals", json!(1)),
        ("not_equals", json!(1)),
        ("greater_than", json!(1)),
        ("greater_than_or_equal", json!(1)),
        ("less_than", json!("b")),
        ("less_than_or_equal", json!("b")),
        ("in", json!([1])),
        ("not_in", json!([1])),
        ("contains", json!("b")),
        ("not_contains", json!("b")),
        ("starts_with", json!("b")),
        ("ends_with", json!("b")),
        ("matches", json!("^b")),
    ];
    for (op, value) in valued {
        guards.push(json!({"op": op, "subject": "input.a", "value": value}));
    }
    for op in [
        "exists",
        "not_exists",
        "is_null",
        "is_not_null",
        "is_truthy",
        "is_falsy",
    ] {
        guards.push(json!({"op": op, "subject": "input.a"}));
    }

    let refused: Vec<Value> = guards
        .into_iter()
        .filter(|guard| {
            planted(document(), "/nodes/1", "when", guard.clone())
                .is_none_or(|value| File::Document.complaints(&value) != Ok(Vec::new()))
        })
        .collect();

    assert_eq!(refused, Vec::<Value>::new());
}

/// A document's schema takes every value of each closed set that the document page gives.
///
/// Scenario: a node of a document that passes is given each join, each error policy and each end of its attempts in turn.
///
/// Expected behavior:
/// - every one of the documents passes.
#[test]
fn each_value_of_a_closed_set_passes() {
    let mut cases = vec![
        (
            "on_error fail_run",
            "/nodes/1",
            "on_error",
            json!("fail_run"),
        ),
        (
            "on_error continue",
            "/nodes/1",
            "on_error",
            json!("continue"),
        ),
        (
            "exhausted fail",
            "/nodes/1/retry",
            "exhausted",
            json!("fail"),
        ),
        (
            "exhausted hold",
            "/nodes/1/retry",
            "exhausted",
            json!("hold"),
        ),
    ];
    for join in [
        "all_success",
        "none_failed_min_one_success",
        "all_done",
        "any_success",
        "any_failed",
        "all_failed",
    ] {
        cases.push((join, "/nodes/1", "join", json!(join)));
    }

    assert_eq!(refused(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema takes a text at each end of each bound of its length that the document page gives.
///
/// Scenario: a document that passes is given, one at a time, a label, a connection, an expression, a pattern, a kind and a version at the very end of its length.
///
/// Expected behavior:
/// - every one of the documents passes.
#[test]
fn a_text_at_each_end_of_its_bound_passes() {
    let long = |n: usize| "a".repeat(n);
    let cases = [
        (
            "a label of 120 characters",
            "/nodes/1",
            "label",
            json!(long(120)),
        ),
        (
            "a connection of 1 character",
            "/nodes/1",
            "connection",
            json!("a"),
        ),
        (
            "a connection of 128 characters",
            "/nodes/1",
            "connection",
            json!(long(128)),
        ),
        (
            "an expression of 8,192 characters",
            "/nodes/1",
            "when",
            json!({"$expr": long(8192)}),
        ),
        (
            "a pattern of 8,192 characters",
            "/nodes/1",
            "when",
            json!({"op": "matches", "subject": "input.a", "value": long(8192)}),
        ),
        (
            "a namespaced kind of 128 characters",
            "/nodes/1",
            "kind",
            json!(format!("shop.{}@1", long(128))),
        ),
        (
            "a kind of kinegraph's own of 128 characters",
            "/nodes/1",
            "kind",
            json!(format!("{}@1", long(128))),
        ),
        (
            "a namespaced kind of 1 character",
            "/nodes/1",
            "kind",
            json!("shop.a@1"),
        ),
        (
            "a kind of kinegraph's own of 1 character",
            "/nodes/1",
            "kind",
            json!("a@1"),
        ),
        (
            "a version of 64 characters",
            "/nodes/1",
            "kind",
            json!(format!("shop.refund@{}", "1".repeat(64))),
        ),
    ];

    assert_eq!(refused(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema takes a number, or a count of nodes, at each end of each bound that the document page gives.
///
/// Scenario: a document that passes is given, one at a time, one node alone, an attempt's time of 1 second, and a retry at each end of its fields' bounds.
///
/// Expected behavior:
/// - every one of the documents passes.
#[test]
fn a_number_at_each_end_of_its_bound_passes() {
    let cases = [
        (
            "one node",
            "",
            "nodes",
            json!([{"id": "start", "kind": "on_start@1"}]),
        ),
        (
            "an attempt's time of 1 second",
            "/nodes/1",
            "timeout_seconds",
            json!(1),
        ),
        ("one attempt", "/nodes/1/retry", "attempts", json!(1)),
        (
            "a first wait of 0",
            "/nodes/1/retry",
            "first_seconds",
            json!(0),
        ),
        ("a factor of 1", "/nodes/1/retry", "factor", json!(1)),
        (
            "a hold of a minute",
            "/nodes/1/retry",
            "hold_seconds",
            json!(60),
        ),
        (
            "a hold of 30 days",
            "/nodes/1/retry",
            "hold_seconds",
            json!(2_592_000),
        ),
    ];

    assert_eq!(refused(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A manifest's schema takes every value of a closed set, and a value at each end of each bound, that the manifest page gives, and a process's `node_kinds`.
///
/// Scenario: manifests that pass, of each shape, are given one at a time each value of a closed set or a value at the very end of a bound, and a process is given `node_kinds`.
///
/// Expected behavior:
/// - every one of the manifests passes.
#[test]
fn a_manifest_with_each_value_and_each_end_of_a_bound_passes() {
    let long = |n: usize| "a".repeat(n);
    let effects = [
        ("connection required", "", "connection", json!("required")),
        ("connection optional", "", "connection", json!("optional")),
        (
            "an attempt's time of 1 second",
            "",
            "timeout_seconds",
            json!(1),
        ),
        (
            "a namespaced kind of 128 characters",
            "",
            "kind",
            json!(format!("shop.{}", long(128))),
        ),
        (
            "a kind of kinegraph's own of 128 characters",
            "",
            "kind",
            json!(long(128)),
        ),
        (
            "a namespaced kind of 1 character",
            "",
            "kind",
            json!("shop.a"),
        ),
        (
            "a kind of kinegraph's own of 1 character",
            "",
            "kind",
            json!("a"),
        ),
        (
            "a version of 64 characters",
            "",
            "version",
            json!("1".repeat(64)),
        ),
    ];
    let processes = [
        (
            "an attempt's time of 1 second",
            "",
            "timeout_seconds",
            json!(1),
        ),
        (
            "a port whose cap is 1",
            "/ports",
            "restock",
            json!({"cap": 1, "schema": {}}),
        ),
        (
            "kinds that the nodes name",
            "",
            "node_kinds",
            json!({"stated_by": "remedies"}),
        ),
    ];
    let triggers = [
        (
            "a kind of 128 characters",
            "",
            "kind",
            json!(format!("tickets.{}", long(128))),
        ),
        ("a kind of 1 character", "", "kind", json!("tickets.a")),
    ];

    assert_eq!(refused(File::Manifest, &effect(), &effects), Ok(Vec::new()));
    assert_eq!(
        refused(File::Manifest, &process(), &processes),
        Ok(Vec::new())
    );
    assert_eq!(
        refused(File::Manifest, &trigger(), &triggers),
        Ok(Vec::new())
    );
}

/// A document's schema takes a message edge's payload that is a literal of every kind, since a payload is a value.
///
/// Scenario: a document that passes is given, one at a time, a message edge whose payload is an object, a list, a number, a boolean, a text and null.
///
/// Expected behavior:
/// - every one of the documents passes.
#[test]
fn a_payload_that_is_a_literal_of_every_kind_passes() {
    let cases: Vec<(String, Value)> = [
        json!({"a": 1}),
        json!([1]),
        json!(1),
        json!(true),
        json!("a"),
        json!(null),
    ]
    .into_iter()
    .map(|payload| (format!("a payload {payload}"), payload))
    .collect();
    let cases: Vec<(&str, &str, &str, Value)> = cases
        .iter()
        .map(|(label, payload)| (label.as_str(), "/messages/0", "payload", payload.clone()))
        .collect();

    assert_eq!(refused(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema takes a name that holds every character its page gives each class, and the shortest name each repeat takes.
///
/// Scenario: a document that passes is given, one at a time, a node's id, a workflow's name and a kind, each holding every character that its page gives its classes, and each at the fewest characters that its pattern repeats.
///
/// Expected behavior:
/// - every one of the documents passes.
#[test]
fn a_name_of_every_character_and_of_the_fewest_its_pattern_takes_passes() {
    let cases = [
        (
            "a node's id of every character its class takes",
            "/nodes/1",
            "id",
            json!("Send_2-x"),
        ),
        ("a node's id of one character", "/nodes/1", "id", json!("a")),
        (
            "a workflow's name of every character its classes take",
            "",
            "name",
            json!("r2-late-9"),
        ),
        (
            "a workflow's name of groups of one character",
            "",
            "name",
            json!("a-b"),
        ),
        (
            "a namespaced kind of every character its classes take",
            "/nodes/1",
            "kind",
            json!("my_shop2.Re-f.u_nd2@1.0-b_C"),
        ),
        (
            "a kind of kinegraph's own of every character its class takes",
            "/nodes/1",
            "kind",
            json!("Tr_an-s2@1"),
        ),
        (
            "a kind with a namespace of one letter",
            "/nodes/1",
            "kind",
            json!("a.refund@1"),
        ),
    ];

    assert_eq!(refused(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A manifest's schema takes a kind and a version that hold every character their page gives each class, and a namespace of one letter.
///
/// Scenario: an effect and a trigger that pass are given, one at a time, a kind and a version holding every character that the manifest page gives their classes, a kind of kinegraph's own, and a kind whose namespace is one letter.
///
/// Expected behavior:
/// - every one of the manifests passes.
#[test]
fn a_kind_and_a_version_of_every_character_their_page_takes_pass() {
    let effects = [
        (
            "a namespaced kind of every character",
            "",
            "kind",
            json!("my_shop2.Re-f.u_nd2"),
        ),
        (
            "a kind of kinegraph's own of every character",
            "",
            "kind",
            json!("Tr_an-s2"),
        ),
        (
            "a kind with a namespace of one letter",
            "",
            "kind",
            json!("a.refund"),
        ),
        (
            "a version of every character",
            "",
            "version",
            json!("1.0-b_C"),
        ),
    ];
    let triggers = [
        (
            "a trigger's kind of every character",
            "",
            "kind",
            json!("my_shop2.Op-e.n_ed2"),
        ),
        (
            "a trigger's kind with a namespace of one letter",
            "",
            "kind",
            json!("a.opened"),
        ),
    ];

    assert_eq!(refused(File::Manifest, &effect(), &effects), Ok(Vec::new()));
    assert_eq!(
        refused(File::Manifest, &trigger(), &triggers),
        Ok(Vec::new())
    );
}

/// A manifest's schema takes an error type that holds every character the errors page gives a part, one of more than two parts, and one whose parts are a letter each.
///
/// Scenario: an effect and a process that pass are given, one at a time, failures under an error type of every character of a part's class, under one of three parts, and under one of two parts of one letter.
///
/// Expected behavior:
/// - every one of the manifests passes.
#[test]
fn an_error_type_of_every_character_and_of_the_fewest_its_pattern_takes_passes() {
    let failure = |error_type: &str| json!({error_type: {"description": "The desk is closed."}});
    let cases = [
        (
            "an error type of every character its class takes",
            "",
            "failures",
            failure("my_shop2.not_found2"),
        ),
        (
            "an error type of three parts",
            "",
            "failures",
            failure("shop.desk.busy"),
        ),
        (
            "an error type whose parts are one letter each",
            "",
            "failures",
            failure("a.b"),
        ),
    ];

    for base in [effect(), process()] {
        assert_eq!(refused(File::Manifest, &base, &cases), Ok(Vec::new()));
    }
}
