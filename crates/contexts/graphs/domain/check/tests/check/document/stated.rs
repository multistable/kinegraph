// SPDX-License-Identifier: Apache-2.0
//! A schema that a node states for a position of `main` (manifest §3, types §2.1): refused,
//! as not checked, where it holds a reference, a base, an anchor or `$schema`, which would be
//! resolved against the port's whole schema; and put in at every position that names its field,
//! under each keyword that holds schemas, while every value that is no position is kept.

use graphs::Name;
use kinegraph_check::{Graph, LockFile, Shape};
use serde_json::{Value, json};

use crate::document::{checked_beside, found};

/// Returns the graph of a start and a node of `shop.ping@1` whose `data_schema` is `stated`,
/// beside a manifest whose `main` emits `main`, of a configuration that declares `data_schema`,
/// an object; or its findings.
fn pinged(main: &Value, stated: &Value) -> Result<Graph, Vec<(String, String)>> {
    let manifest = json!({
        "manifest": 1,
        "kind": "shop.ping",
        "version": "1",
        "shape": "effect",
        "description": "Ping a desk.",
        "config": {
            "type": "object",
            "additionalProperties": false,
            "properties": {"data_schema": {"type": "object"}}
        },
        "ports": {"main": {"schema": main}}
    });
    let document = json!({
        "kinegraph": 1,
        "name": "pings",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "ping", "kind": "shop.ping@1", "with": {"data_schema": stated}}
        ],
        "edges": [{"from": "start", "to": "ping"}]
    });
    let lock_file: LockFile =
        crate::lock::checked(&json!({"lock": 1, "kinds": [manifest]})).unwrap();
    checked_beside(&document, &lock_file)
}

/// Returns `main`'s schema of the node `ping` in `graph`.
fn main_schema(graph: &Graph) -> Value {
    let Shape::Effect(effect) = graph.node(&Name("ping".to_owned())).unwrap().shape() else {
        panic!("ping is no effect");
    };
    Value::Object(effect.main_schema().clone())
}

/// Returns `main`'s schema of an object whose `data` the node states.
fn data() -> Value {
    json!({"type": "object", "properties": {"data": {"x-stated-by": "data_schema"}}})
}

/// A reference in a schema that a node states is refused, as not checked: put in whole at a
/// position of `main`'s schema, it would be resolved against that whole schema and not the
/// node's own; so is each other keyword that resolves against a root.
///
/// Scenario: `main` holds `$defs` of an integer `s` and a `data` that the node states, and the
/// node states a schema of its own `$defs`, of a text `s`, and `"$ref": "#/$defs/s"`; then the
/// node states an object whose property `inner` holds each of `$ref`, `$dynamicRef`, `$id`,
/// `$anchor`, `$dynamicAnchor` and `$schema`, alone.
///
/// Expected behavior:
/// - each is refused with one finding, at the keyword, which names it and says why.
#[test]
fn a_reference_in_a_schema_that_a_node_states_is_refused() {
    let main = json!({
        "type": "object",
        "$defs": {"s": {"type": "integer"}},
        "properties": {"data": {"x-stated-by": "data_schema"}}
    });
    let own = json!({"$defs": {"s": {"type": "string"}}, "$ref": "#/$defs/s"});
    let at = "/nodes/1/with/data_schema";
    let message = |keyword: &str| {
        format!(
            "This build does not check \"{keyword}\" in a schema that a node states for a \
             position of a port, since it would be resolved against the port's whole schema."
        )
    };
    assert_eq!(
        pinged(&main, &own).unwrap_err(),
        [found(&format!("{at}/$ref"), &message("$ref"))]
    );
    for (keyword, value) in [
        ("$ref", json!("#/$defs/s")),
        ("$dynamicRef", json!("#s")),
        ("$id", json!("https://example.com/s")),
        ("$anchor", json!("s")),
        ("$dynamicAnchor", json!("s")),
        (
            "$schema",
            json!("https://json-schema.org/draft/2020-12/schema"),
        ),
    ] {
        let inner = json!({"type": "object", "properties": {"inner": {keyword: value}}});
        let place = format!("{at}/properties/inner/{keyword}");
        let refused = pinged(&data(), &inner).unwrap_err();
        assert_eq!(refused, [found(&place, &message(keyword))], "{keyword}");
    }
}

/// `$defs` alone is no reference, and a value of `enum` is no position: neither is refused.
///
/// Scenario: the node states a schema of `$defs` and no reference; then one whose `enum` lists
/// an object that holds `$ref`.
///
/// Expected behavior:
/// - both are taken, and `data` is each as the node writes it.
#[test]
fn defs_alone_and_a_reference_in_enum_are_taken() {
    let defs = json!({"type": "object", "$defs": {"s": {"type": "string"}}});
    let listed = json!({"enum": [{"$ref": "#/$defs/s"}]});
    for stated in [defs, listed] {
        let graph = pinged(&data(), &stated).unwrap();
        assert_eq!(main_schema(&graph)["properties"]["data"], stated);
    }
}

/// Returns a schema that holds `at` under each keyword whose value is one schema, an object of
/// them by key or a list of them, `items` as both, and `marked` under `enum` and `default` and
/// as the property named `x-stated-by`, which are no positions or mark none.
fn under_each(at: &Value, marked: &Value) -> Value {
    json!({
        "additionalProperties": at, "items": at, "additionalItems": at, "contains": at,
        "not": at, "if": at, "then": at, "else": at, "propertyNames": at,
        "unevaluatedItems": at, "unevaluatedProperties": at, "contentSchema": at,
        "properties": {"a": at, "b": {"items": [at]}, "x-stated-by": {"type": "string"}},
        "patternProperties": {"^a": at}, "$defs": {"a": at}, "definitions": {"a": at},
        "dependentSchemas": {"a": at}, "dependencies": {"a": at},
        "allOf": [at], "anyOf": [at], "oneOf": [at], "prefixItems": [at],
        "enum": [marked], "default": marked
    })
}

/// The node's schema is put in at a position that names its field under every keyword that
/// holds schemas, and every value that is no position is kept as written.
///
/// Scenario: `main`'s schema marks a position under each keyword whose value is one schema, an
/// object of schemas or a list of them, `items` as both; and writes a marked position as a
/// value of `enum` and of `default`, and a property named `x-stated-by`. The node states an
/// integer's schema.
///
/// Expected behavior:
/// - `main`'s schema is the same with each marked position the integer's schema, but for the
///   values of `enum` and `default`, and the property named `x-stated-by`, each as written.
#[test]
fn a_stated_position_under_each_keyword_is_put_in_and_no_other_value_is() {
    let marked = json!({"x-stated-by": "data_schema"});
    let integer = json!({"type": "integer"});
    let graph = pinged(&under_each(&marked, &marked), &integer).unwrap();
    assert_eq!(main_schema(&graph), under_each(&integer, &marked));
}
