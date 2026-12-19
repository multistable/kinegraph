// SPDX-License-Identifier: Apache-2.0
//! Documents planted with one fault each: at the top, on an edge or a message edge, on a node, its retry and its guard.

use serde_json::{Value, json};

use super::{passed, planted};
use crate::schemas::File;

/// A document that passes, which each case plants with one fault. Its node writes a value of each closed set that no case plants, so that each name is held.
fn document() -> Value {
    json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "refund", "kind": "shop.refund@1", "on_error": "continue", "retry": {"attempts": 3, "exhausted": "hold"},
             "when": {"$expr": "input.cents > 0"}, "with": {"order_id": {"$expr": "input.order_id"}}}
        ],
        "edges": [{"from": "start", "to": "refund"}],
        "messages": [{"id": "ask", "from": "start", "to": "refund", "receive": "pick"}]
    })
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
        (
            "a field that an edge does not take",
            "/edges/0",
            "weight",
            json!(1),
        ),
        (
            "a field that a message edge does not take",
            "/messages/0",
            "weight",
            json!(1),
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
        (
            "an error policy that is not one of the two",
            "/nodes/1",
            "on_error",
            json!("ignore"),
        ),
    ];

    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema refuses a node's kind in each form that the document page does not give.
///
/// Scenario: a node of a document that passes is given a kind with one fault at a time.
///
/// Expected behavior:
/// - each of the planted documents is refused, among them a name and a version one character past their bounds.
#[test]
fn a_node_whose_kind_has_a_fault_is_refused() {
    let name = "a".repeat(129);
    let cases = [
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
            "a kind of 129 characters after its namespace",
            "/nodes/1",
            "kind",
            json!(format!("shop.{name}@1")),
        ),
        (
            "a kind of kinegraph's own of 129 characters",
            "/nodes/1",
            "kind",
            json!(format!("{name}@1")),
        ),
        (
            "a kind with an empty version",
            "/nodes/1",
            "kind",
            json!("shop.refund@"),
        ),
        (
            "a namespace with no name after it",
            "/nodes/1",
            "kind",
            json!("shop.@1"),
        ),
        (
            "a kind with no name before its version",
            "/nodes/1",
            "kind",
            json!("@1"),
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
        (
            "a field that a retry does not take",
            "/nodes/1/retry",
            "max_seconds",
            json!(60),
        ),
        (
            "an end of the attempts that is not one of the two",
            "/nodes/1/retry",
            "exhausted",
            json!("retry"),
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

/// A document's schema refuses a field that a predicate does not take, for each form of predicate.
///
/// Scenario: a node's guard is replaced by a predicate of each form, each with one field that the form does not take.
///
/// Expected behavior:
/// - each of the planted documents is refused.
#[test]
fn a_predicate_with_a_field_that_it_does_not_take_is_refused() {
    let cases = [
        (
            "a field that an `and` does not take",
            "/nodes/1",
            "when",
            json!({"op": "and", "mode": "all", "conditions": [{"op": "exists", "subject": "input.a"}, {"op": "exists", "subject": "input.b"}]}),
        ),
        (
            "a field that a comparison does not take",
            "/nodes/1",
            "when",
            json!({"op": "greater_than", "subject": "input.a", "value": 1, "inclusive": true}),
        ),
        (
            "a value given to a test of the subject alone",
            "/nodes/1",
            "when",
            json!({"op": "exists", "subject": "input.a", "value": 1}),
        ),
        (
            "a field that a `not` does not take",
            "/nodes/1",
            "when",
            json!({"op": "not", "condition": {"op": "exists", "subject": "input.a"}, "strict": true}),
        ),
        (
            "a field that `equals` does not take",
            "/nodes/1",
            "when",
            json!({"op": "equals", "subject": "input.a", "value": 1, "strict": true}),
        ),
        (
            "a field that `in` does not take",
            "/nodes/1",
            "when",
            json!({"op": "in", "subject": "input.a", "value": [1], "strict": true}),
        ),
        (
            "a field that `contains` does not take",
            "/nodes/1",
            "when",
            json!({"op": "contains", "subject": "input.a", "value": "b", "strict": true}),
        ),
        (
            "a field that `starts_with` does not take",
            "/nodes/1",
            "when",
            json!({"op": "starts_with", "subject": "input.a", "value": "b", "strict": true}),
        ),
        (
            "a field that `matches` does not take",
            "/nodes/1",
            "when",
            json!({"op": "matches", "subject": "input.a", "value": "b", "strict": true}),
        ),
    ];

    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}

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
