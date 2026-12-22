// SPDX-License-Identifier: Apache-2.0
//! A literal in a node's configuration, held to its kind's `config` at its position by the one
//! validator, and each part of a literal object or list beside an expression at its own; and a
//! field that takes no expression, which holds none at any depth (manifest §2, document §4).

use serde_json::{Value, json};

use crate::document::{NO_EXPRESSION, checked, effect, form, found, pinged};

/// Returns the findings that refuse the [`pinged`] graph whose ping writes `with` under a
/// `config` of `properties`, an exact object; none where it is checked.
fn pinged_with(properties: &Value, with: &Value) -> Vec<(String, String)> {
    let config = json!({
        "type": "object",
        "properties": properties,
        "additionalProperties": false
    });
    pinged(&json!({"with": with}), &json!({"config": config}))
        .err()
        .unwrap_or_default()
}

/// The finding of a literal that does not fit `config`, which takes `expected` where it
/// stands, and finds `found`.
fn unfit(expected: &str, found: &str) -> String {
    format!("The kind's \"config\" takes {expected} here, and this value is {found}.")
}

/// A literal in a field of a node's configuration is held to `config` at the field's position,
/// by the one validator, which follows a `$ref` as the whole of `config` resolves it; each
/// keyword that it does not meet is a finding at the place in the literal that does not meet
/// it, in our words.
///
/// Scenario: `count` takes an integer of at least 1, and `label` takes its type from
/// `#/$defs/label`, text of at most 3 characters, and requires `id` of an object at `pair`;
/// the ping writes in turn `count: 0`, `count: "2"`, `label: "long"`, `pair: {}` and, last,
/// `count: 2` with `label: "ok"`; once where `config` takes an expression at every position,
/// and once where it takes a literal.
///
/// Expected behavior:
/// - `count: 0` is refused at `count`, which takes a number of at least 1;
/// - `count: "2"` at `count`, which takes an integer, and finds text;
/// - `label: "long"` at `label`, through the `$ref`, which takes text of at most 3 characters;
/// - `pair: {}` at `pair`, which does not hold `id`;
/// - `count: 2` and `label: "ok"` are taken, each a literal in the graph.
#[test]
fn a_literal_in_a_node_s_configuration_is_held_to_config_at_its_position() {
    let properties = json!({
        "count": {"type": "integer", "minimum": 1},
        "label": {"$ref": "#/$defs/label"},
        "pair": {"type": "object", "required": ["id"]}
    });
    let defs = json!({"label": {"type": "string", "maxLength": 3}});
    for takes in [true, false] {
        let refused = |with: Value| {
            let mut config = json!({
                "type": "object",
                "properties": properties,
                "$defs": defs,
                "additionalProperties": false
            });
            if takes {
                config["x-takes"] = json!("expression");
            }
            pinged(&json!({"with": with}), &json!({"config": config}))
        };
        let count = "/nodes/1/with/count";
        let least = unfit("a number of at least 1", "a number");
        assert_eq!(
            refused(json!({"count": 0})).unwrap_err(),
            [found(count, &least)]
        );
        let integer = unfit("an integer", "text");
        assert_eq!(
            refused(json!({"count": "2"})).unwrap_err(),
            [found(count, &integer)]
        );
        let most = unfit("text of at most 3 characters", "text");
        let label = "/nodes/1/with/label";
        assert_eq!(
            refused(json!({"label": "long"})).unwrap_err(),
            [found(label, &most)]
        );
        let id = "This object does not hold \"id\", and the kind's \"config\" takes this key, \
                  which is required here.";
        let pair = refused(json!({"pair": {}})).unwrap_err();
        assert_eq!(pair, [found("/nodes/1/with/pair", id)]);
        let graph = refused(json!({"count": 2, "label": "ok"})).unwrap();
        let configuration = effect(&graph, "ping").configuration();
        let forms: Vec<Value> = configuration.values().map(form).collect();
        assert_eq!(forms, [json!({"literal": 2}), json!({"literal": "ok"})]);
    }
}

/// In an object or a list that holds an expression, each largest literal part is held at its
/// own position, where a schema reaches it by `properties`, `additionalProperties`,
/// `prefixItems` or `items`; what `patternProperties` would reach is the run's.
///
/// Scenario: `headers`, `pair` and `tags` each take an expression; `headers` is an exact object
/// of `x-order`, text, and `accept`, one of two texts; `pair`, a list of text and then
/// integers; `tags`, an object whose keys a pattern gives text, and any other key a boolean.
/// The ping writes `headers` with `x-order` an expression, `accept: 5` and `extra: 1`; `pair` with an expression first and `"x"` second; and `tags` with an expression
/// and a number at a key of the pattern; then `pair` alone under a Draft 7 `config`, whose
/// `items` lists text and whose `additionalItems` takes integers; then the first with each
/// literal part fitting.
///
/// Expected behavior:
/// - one finding at `accept`, which takes one of the two texts; one at `extra`, which takes no
///   value; one at the list's second item, which takes an integer; none at `tags`;
/// - under Draft 7, one at the list's second item, which takes an integer;
/// - where each part fits, the graph holds `headers` and `pair` by form, each literal part a
///   literal beside the expression.
#[test]
fn a_literal_part_beside_expressions_is_held_at_its_own_position() {
    let properties = json!({
        "headers": {
            "type": "object",
            "x-takes": "expression",
            "properties": {"x-order": {"type": "string"}, "accept": {"enum": ["json", "text"]}},
            "additionalProperties": false
        },
        "pair": {
            "type": "array",
            "x-takes": "expression",
            "prefixItems": [{"type": "string"}],
            "items": {"type": "integer"}
        },
        "tags": {
            "type": "object",
            "x-takes": "expression",
            "patternProperties": {"^t": {"type": "string"}},
            "additionalProperties": {"type": "boolean"}
        }
    });
    let order = json!({"$expr": "input.order_id"});
    let with = json!({
        "headers": {"x-order": order, "accept": 5, "extra": 1},
        "pair": [order, "x"],
        "tags": {"t1": order, "t2": 5}
    });
    let at = |place: &str| format!("/nodes/1/with/{place}");
    assert_eq!(
        pinged_with(&properties, &with),
        [
            found(
                &at("headers/accept"),
                &unfit("one of [\"json\",\"text\"]", "a number")
            ),
            found(&at("headers/extra"), &unfit("no value", "a number")),
            found(&at("pair/1"), &unfit("an integer", "text")),
        ]
    );
    let drafted = json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "type": "object",
        "properties": {"pair": {
            "x-takes": "expression",
            "items": [{"type": "string"}],
            "additionalItems": {"type": "integer"}
        }},
        "additionalProperties": false
    });
    let with = json!({"with": {"pair": [order, "x"]}});
    let refused = pinged(&with, &json!({"config": drafted})).unwrap_err();
    assert_eq!(
        refused,
        [found(&at("pair/1"), &unfit("an integer", "text"))]
    );
    let with = json!({"headers": {"x-order": order, "accept": "json"}, "pair": [order, 2]});
    let config = json!({"type": "object", "properties": properties, "additionalProperties": false});
    let graph = pinged(&json!({"with": with}), &json!({"config": config})).unwrap();
    let configuration = effect(&graph, "ping").configuration();
    let forms: Vec<Value> = configuration.values().map(form).collect();
    assert_eq!(
        forms,
        [
            json!({"object": [["accept", {"literal": "json"}], ["x-order", {"expression": "input.order_id"}]]}),
            json!({"list": [{"expression": "input.order_id"}, {"literal": 2}]}),
        ]
    );
}

/// A position that takes no expression holds none at any depth inside the literal written
/// there: an object with `$expr` below its top is refused where it stands, in a field that the
/// manifest leaves without `x-takes`, in one that `x-stated-by` names, and in a core kind's
/// schema. A position inside that says `x-takes: expression` takes one, as manifest §2 says.
///
/// Scenario: `note`, with no `x-takes`, holds `{"a": {"$expr": "input.x"}}`, and then
/// `{"a": {"$expr": 5}}`, and then the text `$.input.x`; `data_schema`, which `x-stated-by` names, holds a schema whose
/// `const` is an expression; a transform's `value_schema` holds one whose `default` is one;
/// and `filter`, with no `x-takes`, whose `by` says `x-takes: expression`, holds an expression
/// at `by`.
///
/// Expected behavior:
/// - each object with `$expr` is refused at its own place: in a field of an effect, with why
///   the position takes none; one that is no expression, as no expression; in a core kind's
///   schema, as a schema holds none;
/// - the text `$.input.x` is taken: only where a position takes an expression is a text that is
///   a path refused;
/// - the expression at `by` is taken, by form.
#[test]
fn a_field_that_takes_no_expression_holds_none_at_any_depth() {
    let takes_none = "This position takes no expression, as the kind's manifest leaves it without \
                \"x-takes\", and this value is one: write a literal.";
    let note = json!({"note": {"type": "object"}});
    let inside = json!({"note": {"a": {"$expr": "input.x"}}});
    let refused = pinged_with(&note, &inside);
    assert_eq!(refused, [found("/nodes/1/with/note/a", takes_none)]);
    let broken = json!({"note": {"a": {"$expr": 5}}});
    let refused = pinged_with(&note, &broken);
    assert_eq!(refused, [found("/nodes/1/with/note/a", NO_EXPRESSION)]);
    let text = json!({"note": {"type": "string"}});
    assert_eq!(pinged_with(&text, &json!({"note": "$.input.x"})), []);
    let data = json!({"type": "object", "properties": {"data": {"x-stated-by": "data_schema"}}});
    let config = json!({
        "type": "object",
        "properties": {"data_schema": {"type": "object"}},
        "additionalProperties": false
    });
    let schema = json!({"const": {"$expr": "input.x"}});
    let manifest = json!({"config": config, "ports": {"main": {"schema": data}}});
    let refused = pinged(&json!({"with": {"data_schema": schema}}), &manifest).unwrap_err();
    assert_eq!(
        refused,
        [found("/nodes/1/with/data_schema/const", takes_none)]
    );
    let held = "A schema is a literal, which holds no expression at any position inside it, and \
                this object is one.";
    let transform = json!({
        "kinegraph": 1,
        "name": "made",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "made", "kind": "transform@1", "with": {
                "value": 1,
                "value_schema": {"type": "integer", "default": {"$expr": "input.x"}}
            }}
        ],
        "edges": [{"from": "start", "to": "made"}]
    });
    let refused = checked(&transform).unwrap_err();
    assert_eq!(refused, [found("/nodes/1/with/value_schema/default", held)]);
    let filter = json!({
        "filter": {
            "type": "object",
            "properties": {"by": {"type": "string", "x-takes": "expression"}}
        }
    });
    let config = json!({"type": "object", "properties": filter, "additionalProperties": false});
    let with = json!({"filter": {"by": {"$expr": "input.by"}}});
    let graph = pinged(&json!({"with": with}), &json!({"config": config})).unwrap();
    let configuration = effect(&graph, "ping").configuration();
    let forms: Vec<Value> = configuration.values().map(form).collect();
    assert_eq!(
        forms,
        [json!({"object": [["by", {"expression": "input.by"}]]})]
    );
}
