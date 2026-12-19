// SPDX-License-Identifier: Apache-2.0
//! Where an expression may stand, and where a literal alone may (document §4, manifest §4): a document's output, a message edge's payload, a node's configuration and an example's configuration, each planted with the forms of value that it takes and with the objects holding the key `$expr` that it refuses; and an expression as its own definition states it.

use serde_json::{Value, json};

use super::documents::document;
use super::manifests::effect;
use super::{passed, planted, refused};
use crate::schemas::File;

/// Returns cases that plant each value at `key` of the object at `pointer`, each named for where it stands and what it is.
fn at<'a>(
    pointer: &'a str,
    key: &'a str,
    values: &'a [(String, Value)],
) -> Vec<(&'a str, &'a str, &'a str, Value)> {
    values
        .iter()
        .map(|(label, value)| (label.as_str(), pointer, key, value.clone()))
        .collect()
}

/// Returns each value with its name, each name opened by `place`.
fn named(place: &str, values: Vec<(&str, Value)>) -> Vec<(String, Value)> {
    values
        .into_iter()
        .map(|(what, value)| (format!("{place} that is {what}"), value))
        .collect()
}

/// A document's schema refuses, where a value stands, an object with the key `$expr` that is no expression, alone or inside an object or a list written there.
///
/// Scenario: a document that passes is given, one at a time, as its output and as a message edge's payload, an expression whose text is a number, one that says a language, one with another key beside it, one past 8,192 characters, and such an object inside a list inside an object or inside an object.
///
/// Expected behavior:
/// - each of the documents is refused.
#[test]
fn an_object_with_the_key_expr_that_is_no_expression_is_refused_where_a_value_stands() {
    let neither = |place| {
        named(
            place,
            vec![
                ("an expression whose text is a number", json!({"$expr": 1})),
                (
                    "an expression in a language",
                    json!({"$expr": "input.a", "lang": "cel"}),
                ),
                (
                    "an expression with another key beside it",
                    json!({"$expr": "input.a", "note": "x"}),
                ),
                (
                    "an expression of 8,193 characters",
                    json!({"$expr": "a".repeat(8193)}),
                ),
                (
                    "such an object in a list in an object",
                    json!({"a": [{"$expr": 1}]}),
                ),
                (
                    "such an object in an object",
                    json!({"a": {"$expr": "input.a", "note": "x"}}),
                ),
            ],
        )
    };
    let outputs = neither("an output");
    let payloads = neither("a payload");
    let mut cases = at("", "output", &outputs);
    cases.extend(at("/messages/0", "payload", &payloads));

    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema takes, where a value stands, an expression, a literal, and a literal that holds an expression at any position.
///
/// Scenario: a document that passes is given, one at a time, as its output and as a message edge's payload, an expression, one of 8,192 characters, an object that holds an expression inside a list, and a nested object and list of literals.
///
/// Expected behavior:
/// - every one of the documents passes.
#[test]
fn a_value_of_each_form_passes_where_a_value_stands() {
    let values = |place| {
        named(
            place,
            vec![
                ("an expression", json!({"$expr": "steps.refund.output"})),
                (
                    "an expression of 8,192 characters",
                    json!({"$expr": "a".repeat(8192)}),
                ),
                (
                    "an object that holds an expression in a list",
                    json!({"a": [{"$expr": "input.b"}, 1]}),
                ),
                (
                    "a nested object and list of literals",
                    json!({"a": [1, {"b": null}]}),
                ),
            ],
        )
    };
    let outputs = values("an output");
    let payloads = values("a payload");
    let mut cases = at("", "output", &outputs);
    cases.extend(at("/messages/0", "payload", &payloads));

    assert_eq!(refused(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema refuses, in a node's configuration, an object with the key `$expr` that is neither an expression nor a guard's, at any depth, and a configuration that is an expression as a whole.
///
/// Scenario: a node's configuration, which passes, is given, one at a time, a field that holds an expression whose text is a number, one with another key beside it, a guard in another language, such a guard inside an object inside a list, and such an expression inside a list inside an object; and then the node's configuration is an expression.
///
/// Expected behavior:
/// - each of the documents is refused.
#[test]
fn an_object_with_the_key_expr_that_is_no_expression_is_refused_in_a_configuration() {
    let fields = named(
        "a field",
        vec![
            ("an expression whose text is a number", json!({"$expr": 1})),
            (
                "an expression with another key beside it",
                json!({"$expr": "input.a", "note": "x"}),
            ),
            (
                "a guard in another language",
                json!({"$expr": "input.a", "lang": "python"}),
            ),
            (
                "a list of objects, one of which holds a guard in another language",
                json!([{"port": "large", "when": {"$expr": "input.a", "lang": "python"}}]),
            ),
            (
                "an object that holds such an expression in a list",
                json!({"a": [{"$expr": 1}]}),
            ),
        ],
    );
    let mut cases = at("/nodes/1/with", "order_id", &fields);
    cases.push((
        "a configuration that is an expression",
        "/nodes/1",
        "with",
        json!({"$expr": "input.order_id"}),
    ));

    assert_eq!(passed(File::Document, &document(), &cases), Ok(Vec::new()));
}

/// A document's schema takes, in a node's configuration, a value of each form and a guard of each form, at any depth.
///
/// Scenario: a node's configuration, which passes, is given, one at a time, a field that holds an expression of 8,192 characters, a list of cases whose guard is in CEL, a guard that says `jsonata`, a predicate, an object that holds an expression beside a text, a nested object and list of literals, and a template.
///
/// Expected behavior:
/// - every one of the documents passes.
#[test]
fn a_value_and_a_guard_of_each_form_pass_in_a_configuration() {
    let fields = named(
        "a field",
        vec![
            (
                "an expression of 8,192 characters",
                json!({"$expr": "a".repeat(8192)}),
            ),
            (
                "a list of cases whose guard is in CEL",
                json!([{"port": "large", "when": {"$expr": "input.cents > 10000", "lang": "cel"}}]),
            ),
            (
                "a guard that says `jsonata`",
                json!({"$expr": "input.cents > 0", "lang": "jsonata"}),
            ),
            ("a predicate", json!({"op": "exists", "subject": "input.a"})),
            (
                "an object that holds an expression beside a text",
                json!({"x-order": {"$expr": "input.order_id"}, "accept": "application/json"}),
            ),
            (
                "a nested object and list of literals",
                json!({"a": [1, {"b": null}]}),
            ),
            ("a template", json!("Order {{ input.order_id }}")),
        ],
    );

    assert_eq!(
        refused(
            File::Document,
            &document(),
            &at("/nodes/1/with", "order_id", &fields)
        ),
        Ok(Vec::new())
    );
}

/// A manifest's schema takes an example's configuration of literals, and refuses one that holds an expression at any depth, since its reads are resolved.
///
/// Scenario: an effect that passes is given an example whose configuration holds a nested object and list of literals; then, one at a time, one whose field holds an expression, one that is an expression as a whole, and one whose field holds an expression inside a list or inside an object.
///
/// Expected behavior:
/// - the effect with the configuration of literals passes;
/// - each of the others is refused.
#[test]
fn an_example_takes_literals_and_refuses_an_expression() {
    let example = |with| json!([{"with": with, "port": "main", "output": {}}]);
    let literals = example(json!({"order_id": "o1", "lines": [1, {"b": null}]}));
    let cases = [
        (
            "a field that holds an expression",
            "",
            "examples",
            example(json!({"order_id": {"$expr": "input.x"}})),
        ),
        (
            "a configuration that is an expression",
            "",
            "examples",
            example(json!({"$expr": "input.x"})),
        ),
        (
            "an expression in a list",
            "",
            "examples",
            example(json!({"order_id": [{"$expr": "input.x"}]})),
        ),
        (
            "an expression in an object",
            "",
            "examples",
            example(json!({"order_id": {"k": {"$expr": "input.x"}}})),
        ),
    ];

    assert_eq!(
        planted(effect(), "", "examples", literals).map(|value| File::Manifest.complaints(&value)),
        Some(Ok(Vec::new()))
    );
    assert_eq!(passed(File::Manifest, &effect(), &cases), Ok(Vec::new()));
}

/// An expression, as its own definition in the document's schema states it, holds its text alone.
///
/// Scenario: the definition `Expression`, read alone as a reader in another language may read it, is given an expression, an empty object, an expression in a language and one whose text is a number.
///
/// Expected behavior:
/// - the expression passes;
/// - each of the others is refused.
#[test]
fn an_expression_holds_its_text_alone() {
    let complaints = |value| File::Document.complaints_of("Expression", &value);

    assert_eq!(complaints(json!({"$expr": "input.a"})), Ok(Vec::new()));
    for other in [
        json!({}),
        json!({"$expr": "input.a", "lang": "cel"}),
        json!({"$expr": 1}),
    ] {
        assert_ne!(complaints(other.clone()), Ok(Vec::new()), "{other}");
    }
}
