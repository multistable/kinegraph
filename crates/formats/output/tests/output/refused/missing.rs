// SPDX-License-Identifier: Apache-2.0
//! Files planted with a field that their page requires left out: a document's top, node, edge, message edge, expression and predicate, and a manifest of each shape, its ports and examples, and the lock file.

use serde_json::{Value, json};

use super::documents::document;
use super::manifests::{effect, process, trigger};
use super::{left_out, planted};
use crate::schemas::File;

/// Returns the document with `guard` as its node's guard.
fn guarded(guard: Value) -> Value {
    planted(document(), "/nodes/1", "when", guard).unwrap_or(Value::Null)
}

/// A document's schema refuses a document that leaves out a field that the document page requires.
///
/// Scenario: a document that passes is given, one at a time, without each field that its top, a node, an edge, a message edge and an expression require.
///
/// Expected behavior:
/// - each of the documents is refused.
#[test]
fn a_document_without_a_required_field_is_refused() {
    let cases = [
        ("the version of the format", "", "kinegraph"),
        ("the name", "", "name"),
        ("the nodes", "", "nodes"),
        ("a node's id", "/nodes/1", "id"),
        ("a node's kind", "/nodes/1", "kind"),
        ("an edge's node that it leaves", "/edges/0", "from"),
        ("an edge's node that it reaches", "/edges/0", "to"),
        ("a message edge's id", "/messages/0", "id"),
        (
            "a message edge's node that it leaves",
            "/messages/0",
            "from",
        ),
        ("a message edge's node that it reaches", "/messages/0", "to"),
        ("a message edge's receive", "/messages/0", "receive"),
        ("an expression's text", "/nodes/1/when", "$expr"),
    ];

    assert_eq!(
        left_out(File::Document, &document(), &cases),
        Ok(Vec::new())
    );
}

/// A document's schema refuses a predicate that leaves out a field that its form requires.
///
/// Scenario: a document whose node's guard is a predicate of each form is given, one at a time, the predicate without each of its fields, its `op` among them.
///
/// Expected behavior:
/// - each predicate whole passes;
/// - each of the documents is refused.
#[test]
fn a_predicate_without_a_required_field_is_refused() {
    let test = json!({"op": "exists", "subject": "input.a"});
    let forms = [
        json!({"op": "and", "conditions": [test, test]}),
        json!({"op": "not", "condition": test}),
        json!({"op": "equals", "subject": "input.a", "value": 1}),
        json!({"op": "greater_than", "subject": "input.a", "value": 1}),
        json!({"op": "in", "subject": "input.a", "value": [1]}),
        json!({"op": "contains", "subject": "input.a", "value": "a"}),
        json!({"op": "starts_with", "subject": "input.a", "value": "a"}),
        json!({"op": "matches", "subject": "input.a", "value": "^a"}),
        test.clone(),
    ];
    let mut passed = Vec::new();

    for form in forms {
        let base = guarded(form.clone());
        assert_eq!(File::Document.complaints(&base), Ok(Vec::new()), "{form}");
        let fields: Vec<String> = form
            .as_object()
            .into_iter()
            .flat_map(|form| form.keys().cloned())
            .collect();
        let cases: Vec<(&str, &str, &str)> = fields
            .iter()
            .map(|key| (key.as_str(), "/nodes/1/when", key.as_str()))
            .collect();
        passed.extend(
            left_out(File::Document, &base, &cases)
                .map(|left| {
                    left.into_iter()
                        .map(|key| format!("{} without {key}", form["op"]))
                })
                .into_iter()
                .flatten(),
        );
    }

    assert_eq!(passed, Vec::<String>::new());
}

/// A manifest's schema refuses a manifest of each shape, and a lock file, that leaves out a field that its page requires.
///
/// Scenario: manifests of each shape that pass, one with an example, one whose nodes state its ports and one whose nodes name kinds, and a lock file, are given, one at a time, without each field that they require.
///
/// Expected behavior:
/// - each of the manifests and the lock file is refused.
#[test]
fn a_manifest_without_a_required_field_is_refused() {
    // Touched so that the semantic run asks the rule, as now worded, of this test. Dropped before landing.
    let head = |key: &'static str| (key, "", key);
    let mut shapes = Vec::new();
    for base in [effect(), process()] {
        for key in [
            "manifest",
            "kind",
            "version",
            "shape",
            "description",
            "config",
            "ports",
        ] {
            shapes.push((base.clone(), head(key)));
        }
    }
    for key in [
        "manifest",
        "kind",
        "version",
        "shape",
        "description",
        "config",
    ] {
        shapes.push((trigger(), head(key)));
    }
    shapes.push((effect(), ("an effect's main port", "/ports", "main")));
    shapes.push((
        effect(),
        ("an effect's port's schema", "/ports/main", "schema"),
    ));
    shapes.push((
        process(),
        ("a process's port's schema", "/ports/picked", "schema"),
    ));
    shapes.push((trigger(), head("event")));
    let example = planted(
        effect(),
        "",
        "examples",
        json!([{"with": {}, "port": "main", "output": {}}]),
    )
    .unwrap_or(Value::Null);
    for key in ["with", "port", "output"] {
        shapes.push((example.clone(), (key, "/examples/0", key)));
    }
    let stated = planted(
        process(),
        "",
        "node_ports",
        json!({"stated_by": "ports", "schema": {}}),
    )
    .unwrap_or(Value::Null);
    for key in ["stated_by", "schema"] {
        shapes.push((stated.clone(), (key, "/node_ports", key)));
    }
    let named = planted(
        process(),
        "",
        "node_kinds",
        json!({"stated_by": "remedies"}),
    )
    .unwrap_or(Value::Null);
    shapes.push((named, ("stated_by", "/node_kinds", "stated_by")));
    let lock = json!({"lock": 1, "kinds": [effect()]});

    for (base, case) in shapes {
        assert_eq!(File::Manifest.complaints(&base), Ok(Vec::new()));
        assert_eq!(left_out(File::Manifest, &base, &[case]), Ok(Vec::new()));
    }
    assert_eq!(
        left_out(File::Lock, &lock, &[head("lock"), head("kinds")]),
        Ok(Vec::new())
    );
}
