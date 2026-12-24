// SPDX-License-Identifier: Apache-2.0
//! A schema that a node states for a position of `main` (manifest §3, types §2.1): refused, as not
//! checked, where it holds a reference, a base or an anchor, which would be resolved against the
//! port's whole schema, or `$schema`, since the draft of such a schema is not the schema's to
//! name; refused where it holds `x-stated-by`, which marks a position of a manifest's port, or
//! where the validator does not read it; and put in at every position that names its field,
//! under each keyword that holds schemas, while every value that is no position is kept.

use graphs::Rule;
use kinegraph_check::Graph;
use serde_json::{Value, json};

use crate::document::{Found, effect, found, judges_as, pinged};

/// Returns the graph of a start and a node of `shop.ping@1` whose `data_schema` is `stated`,
/// beside a manifest whose `main` emits `main`, of a configuration that declares `data_schema`,
/// an object; or its findings.
fn stating(main: &Value, stated: &Value) -> Result<Graph, Vec<Found>> {
    let config = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {"data_schema": {"type": "object"}}
    });
    let manifest = json!({"config": config, "ports": {"main": {"schema": main}}});
    pinged(&json!({"with": {"data_schema": stated}}), &manifest)
}

/// Returns `main`'s schema of an object whose `data` the node states.
fn data() -> Value {
    json!({"type": "object", "properties": {"data": {"x-stated-by": "data_schema"}}})
}

/// A schema that a node states, put in whole at a position of `main`'s schema, holds no reference,
/// base or anchor, which would be resolved against that whole schema, and no `$schema`, since the
/// draft of such a schema is not the schema's to name; nor `x-stated-by`, which marks a position
/// of a manifest's port.
///
/// Scenario: `main` holds `$defs` of an integer `s` and a `data` that the node states, and the
/// node states a schema of its own `$defs`, of a text `s`, and `"$ref": "#/$defs/s"`; then the
/// node states an object whose property `inner` holds each of `$ref`, `$dynamicRef`, `$id`,
/// `$anchor`, `$dynamicAnchor`, `$schema` and `x-stated-by`, alone.
///
/// Expected behavior:
/// - each is refused with one finding, at the keyword, which names it and says why.
#[test]
fn a_reference_a_draft_or_a_marker_in_a_schema_that_a_node_states_is_refused() {
    let main = json!({
        "type": "object",
        "$defs": {"s": {"type": "integer"}},
        "properties": {"data": {"x-stated-by": "data_schema"}}
    });
    let own = json!({"$defs": {"s": {"type": "string"}}, "$ref": "#/$defs/s"});
    let at = "/nodes/1/with/data_schema";
    let resolved = |keyword: &str| {
        format!(
            "This build does not check \"{keyword}\" in a schema that a node states for a \
             position of a port, since it would be resolved against the port's whole schema."
        )
    };
    assert_eq!(
        stating(&main, &own).unwrap_err(),
        [found(
            &format!("{at}/$ref"),
            Rule::NotChecked,
            &resolved("$ref")
        )]
    );
    let draft = "This build does not check \"$schema\" in a schema that a node states for a \
                 position of a port, since the draft of such a schema is not the schema's to \
                 name.";
    let marker = "\"x-stated-by\" marks a position of a manifest's port that each node states, \
                  and this schema is a node's, where it marks none.";
    for (keyword, value, rule, message) in [
        (
            "$ref",
            json!("#/$defs/s"),
            Rule::NotChecked,
            resolved("$ref"),
        ),
        (
            "$dynamicRef",
            json!("#s"),
            Rule::NotChecked,
            resolved("$dynamicRef"),
        ),
        (
            "$id",
            json!("https://example.com/s"),
            Rule::NotChecked,
            resolved("$id"),
        ),
        ("$anchor", json!("s"), Rule::NotChecked, resolved("$anchor")),
        (
            "$dynamicAnchor",
            json!("s"),
            Rule::NotChecked,
            resolved("$dynamicAnchor"),
        ),
        (
            "$schema",
            json!("https://json-schema.org/draft/2020-12/schema"),
            Rule::NotChecked,
            draft.to_owned(),
        ),
        (
            "x-stated-by",
            json!("data_schema"),
            Rule::FieldNotTaken,
            marker.to_owned(),
        ),
    ] {
        let inner = json!({"type": "object", "properties": {"inner": {keyword: value}}});
        let place = format!("{at}/properties/inner/{keyword}");
        let refused = stating(&data(), &inner).unwrap_err();
        assert_eq!(refused, [found(&place, rule, &message)], "{keyword}");
    }
}

/// A schema that a node states is read by the validator, as `config` is, and what it does not
/// read is refused, at the node's field, in the sentence of `config`'s that names the stated
/// schema.
///
/// Scenario: the node states a schema whose `type` is 5; one whose `type` is `strin`; and one
/// of text whose pattern looks ahead, which the pages take and the validator does not read.
///
/// Expected behavior:
/// - each is refused with one finding, at the keyword.
#[test]
fn a_schema_that_the_validator_does_not_read_is_refused_where_a_node_states_it() {
    let at = "/nodes/1/with/data_schema";
    let draft = "The stated schema is a schema of its draft, and the draft's own schema refuses it \
                 here.";
    let refused = stating(&data(), &json!({"type": 5})).unwrap_err();
    assert_eq!(
        refused,
        [found(&format!("{at}/type"), Rule::SchemaUnread, draft)]
    );
    let refused = stating(&data(), &json!({"type": "strin"})).unwrap_err();
    assert_eq!(
        refused,
        [found(&format!("{at}/type"), Rule::SchemaUnread, draft)]
    );
    let pattern = "A pattern is a regular expression that Rust's \"regex\" crate builds, which \
                   has no look-around and no back-reference and is within the size that the crate \
                   builds, and the crate does not build this one.";
    let ahead = json!({"type": "string", "pattern": "(?=a)"});
    let refused = stating(&data(), &ahead).unwrap_err();
    assert_eq!(
        refused,
        [found(&format!("{at}/pattern"), Rule::SchemaUnread, pattern)]
    );
}

/// `$defs` alone is no reference, and a value of `enum`, `const`, `default` or `examples` is no
/// position: none of them is refused.
///
/// Scenario: the node states a schema of `$defs` and no reference; then one whose `enum` lists
/// an object that holds `$ref`; whose `const` is one; whose `default` is one; and whose
/// `examples` list one.
///
/// Expected behavior:
/// - each is taken;
/// - `data` is judged as the node writes it, where the node's schema refuses a value: by the
///   first three.
#[test]
fn defs_alone_and_a_reference_in_enum_const_default_or_examples_are_taken() {
    let referring = json!({"$ref": "#/$defs/s"});
    let values = [referring.clone(), json!(1)];
    for stated in [
        json!({"type": "object", "$defs": {"s": {"type": "string"}}}),
        json!({"enum": [referring]}),
        json!({"const": referring}),
    ] {
        let graph = stating(&data(), &stated).unwrap();
        let main = effect(&graph, "ping").main_validator();
        judges_as(main, "/properties/data", &stated, &values);
    }
    for stated in [
        json!({"default": referring}),
        json!({"examples": [referring]}),
    ] {
        assert!(stating(&data(), &stated).is_ok(), "{stated}");
    }
}

/// Returns a schema of 2020-12 that holds `at` under each keyword whose value is one schema, an
/// object of them by key or a list of them; `marked` as the value of `enum`, `const`, `default`
/// and `examples`, which hold no position; and a property named `x-stated-by`, a schema of text.
fn under_each(at: &Value, marked: &Value) -> Value {
    json!({
        "additionalProperties": at, "items": at, "additionalItems": at, "contains": at,
        "not": at, "if": at, "then": at, "else": at, "propertyNames": at,
        "unevaluatedItems": at, "unevaluatedProperties": at, "contentSchema": at,
        "properties": {"a": at, "x-stated-by": {"type": "string"}},
        "patternProperties": {"^a": at}, "$defs": {"a": at}, "definitions": {"a": at},
        "dependentSchemas": {"a": at}, "dependencies": {"a": at},
        "allOf": [at], "anyOf": [at], "oneOf": [at], "prefixItems": [at],
        "enum": [marked], "const": marked, "default": marked, "examples": [marked]
    })
}

/// The node's schema is put in at a position that names its field under every keyword that
/// holds schemas, and every value that is no position is kept as written.
///
/// Scenario: `main`'s schema marks a position under each keyword whose value is one schema, an
/// object of schemas or a list of them; writes a marked position as the value of `enum`,
/// `const`, `default` and `examples`; and `properties` names a property `x-stated-by`, a schema
/// of text. The node states an integer's schema.
///
/// Expected behavior:
/// - at each marked position that the validator reads as a subschema, `main`'s validator judges
///   a value as the integer's schema does;
/// - under `dependencies`, which the validator applies and `Validator::at` does not reach, an
///   object with the key `a` is judged against the integer's schema written there, and one
///   without it is not;
/// - the property named `x-stated-by`, which is a property, never the mark, is judged as the
///   text's schema written there;
/// - `const` and `enum` take the mark and refuse another value, each expecting the mark as
///   written.
#[test]
fn a_stated_position_under_each_keyword_is_put_in_and_enum_const_default_and_examples_are_kept() {
    let marked = json!({"x-stated-by": "data_schema"});
    let integer = json!({"type": "integer"});
    let graph = stating(&under_each(&marked, &marked), &integer).unwrap();
    let main = effect(&graph, "ping").main_validator();
    for at in POSITIONS {
        judges_as(main, at, &integer, &[json!(1), json!("a")]);
    }
    let dependencies = |value: &Value| -> Vec<_> {
        (main.unmet(value).into_iter())
            .map(|unmet| (unmet.keyword, unmet.keyword_at.as_str().to_owned()))
            .filter(|(_, keyword_at)| keyword_at.starts_with("/dependencies/"))
            .collect()
    };
    let unmet = [("type".to_owned(), "/dependencies/a/type".to_owned())];
    assert_eq!(dependencies(&json!({"a": 1})), unmet);
    assert_eq!(dependencies(&json!({"b": 1})), []);
    let text = json!({"type": "string"});
    judges_as(
        main,
        "/properties/x-stated-by",
        &text,
        &[json!("a"), json!(1)],
    );
    let kept = |value: &Value| -> Vec<_> {
        (main.unmet(value).into_iter())
            .filter(|unmet| ["const", "enum"].contains(&unmet.keyword.as_str()))
            .map(|unmet| (unmet.keyword, unmet.expected))
            .collect()
    };
    assert_eq!(kept(&marked), []);
    let refused = [
        ("const".to_owned(), Some(marked.clone())),
        ("enum".to_owned(), Some(json!([marked]))),
    ];
    assert_eq!(kept(&json!(true)), refused);
}

/// The positions at which `under_each` holds a schema that `Validator::at` reaches as a
/// subschema in the 2020-12 draft: not `additionalItems`, which that draft does not read, and
/// at which a run holds nothing; nor `dependencies`, which the validator applies and `at` does
/// not reach, and which the test holds by what the validator judges.
const POSITIONS: [&str; 20] = [
    "/additionalProperties",
    "/items",
    "/contains",
    "/not",
    "/if",
    "/then",
    "/else",
    "/propertyNames",
    "/unevaluatedItems",
    "/unevaluatedProperties",
    "/contentSchema",
    "/properties/a",
    "/patternProperties/^a",
    "/$defs/a",
    "/definitions/a",
    "/dependentSchemas/a",
    "/allOf/0",
    "/anyOf/0",
    "/oneOf/0",
    "/prefixItems/0",
];
