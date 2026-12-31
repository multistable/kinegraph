// SPDX-License-Identifier: Apache-2.0
//! A literal in a node's configuration, held to its kind's `config` at its position by the one
//! validator, and each part of a literal object or list beside an expression at its own; and a
//! field that takes no expression, which holds none at any depth (manifest §2, document §4).

use graphs::Rule;
use serde_json::{Value, json};

use crate::document::{Found, NO_EXPRESSION, checked, effect, form, found, pinged};

/// Returns the findings that refuse the [`pinged`] graph whose ping writes `with` under a
/// `config` of `properties`, an exact object; none where it is checked.
fn pinged_with(properties: &Value, with: &Value) -> Vec<Found> {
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
/// `#/$defs/label`, text of at most 3 characters, requires `id` of an object at `pair`, and
/// takes at `codes` an object whose keys start `x-`; the ping writes in turn `count: 0`,
/// `count: "2"`, `label: "long"`, `pair: {}`, `codes: {"y": 1}` and, last,
/// `count: 2` with `label: "ok"`; once where `config` takes an expression at every position,
/// and once where it takes a literal.
///
/// Expected behavior:
/// - `count: 0` is refused at `count`, which takes a number of at least 1;
/// - `count: "2"` at `count`, which takes an integer, and finds text;
/// - `label: "long"` at `label`, through the `$ref`, which takes text of at most 3 characters;
/// - `pair: {}` at `pair`, which does not hold `id`;
/// - `codes: {"y": 1}` at `codes`, of its keys: it holds one that does not fit;
/// - `count: 2` and `label: "ok"` are taken, each a literal in the graph.
#[test]
fn a_literal_in_a_node_s_configuration_is_held_to_config_at_its_position() {
    let properties = json!({
        "count": {"type": "integer", "minimum": 1},
        "label": {"$ref": "#/$defs/label"},
        "pair": {"type": "object", "required": ["id"]},
        "codes": {"type": "object", "propertyNames": {"pattern": "^x-"}}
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
            [found(count, Rule::DoesNotPass, &least)]
        );
        let integer = unfit("an integer", "text");
        assert_eq!(
            refused(json!({"count": "2"})).unwrap_err(),
            [found(count, Rule::DoesNotPass, &integer)]
        );
        let most = unfit("text of at most 3 characters", "text");
        let label = "/nodes/1/with/label";
        assert_eq!(
            refused(json!({"label": "long"})).unwrap_err(),
            [found(label, Rule::DoesNotPass, &most)]
        );
        let id = "This object does not hold \"id\", and the kind's \"config\" takes this key, \
                  which is required here.";
        let pair = refused(json!({"pair": {}})).unwrap_err();
        assert_eq!(pair, [found("/nodes/1/with/pair", Rule::DoesNotPass, id)]);
        let key = "The kind's \"config\" takes an object whose every key is text in which the \
                   pattern \"^x-\" is found here, and this object holds a key that does not fit.";
        let codes = refused(json!({"codes": {"y": 1}})).unwrap_err();
        assert_eq!(
            codes,
            [found("/nodes/1/with/codes", Rule::DoesNotPass, key)]
        );
        let graph = refused(json!({"count": 2, "label": "ok"})).unwrap();
        let configuration = effect(&graph, "ping").manifested().configuration();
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
/// The ping writes `headers` with `x-order` an expression, `accept: 5` and `extra: 1`; `pair`
/// with an expression first and `"x"` second; and `tags` with an expression and a number at a
/// key of the pattern; then the first with each literal part fitting.
///
/// Expected behavior:
/// - one finding at `accept`, which takes one of the two texts; one at `extra`, which takes no
///   value; one at the list's second item, which takes an integer; none at `tags`;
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
                Rule::DoesNotPass,
                &unfit("one of [\"json\",\"text\"]", "a number")
            ),
            found(
                &at("headers/extra"),
                Rule::DoesNotPass,
                &unfit("no value", "a number")
            ),
            found(
                &at("pair/1"),
                Rule::DoesNotPass,
                &unfit("an integer", "text")
            ),
        ]
    );
    let with = json!({"headers": {"x-order": order, "accept": "json"}, "pair": [order, 2]});
    let config = json!({"type": "object", "properties": properties, "additionalProperties": false});
    let graph = pinged(&json!({"with": with}), &json!({"config": config})).unwrap();
    let configuration = effect(&graph, "ping").manifested().configuration();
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
/// `{"a": {"$expr": 5}}`, and then the text `$.input.x`; `data_schema`, which `x-stated-by`
/// names, holds a schema whose `const` is an expression; a transform's `value_schema` holds one whose `default` is one;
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
    assert_eq!(
        refused,
        [found(
            "/nodes/1/with/note/a",
            Rule::ExpressionNotTaken,
            takes_none
        )]
    );
    let broken = json!({"note": {"a": {"$expr": 5}}});
    let refused = pinged_with(&note, &broken);
    assert_eq!(
        refused,
        [found(
            "/nodes/1/with/note/a",
            Rule::WrongForm,
            NO_EXPRESSION
        )]
    );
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
        [found(
            "/nodes/1/with/data_schema/const",
            Rule::ExpressionNotTaken,
            takes_none
        )]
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
    assert_eq!(
        refused,
        [found(
            "/nodes/1/with/value_schema/default",
            Rule::ExpressionNotTaken,
            held
        )]
    );
    let filter = json!({
        "filter": {
            "type": "object",
            "properties": {"by": {"type": "string", "x-takes": "expression"}}
        }
    });
    let config = json!({"type": "object", "properties": filter, "additionalProperties": false});
    let with = json!({"filter": {"by": {"$expr": "input.by"}}});
    let graph = pinged(&json!({"with": with}), &json!({"config": config})).unwrap();
    let configuration = effect(&graph, "ping").manifested().configuration();
    let forms: Vec<Value> = configuration.values().map(form).collect();
    assert_eq!(
        forms,
        [json!({"object": [["by", {"expression": "input.by"}]]})]
    );
}

/// The walk reads `config` in its draft (types §2.1): in Draft 7, a list of `items` and then
/// `additionalItems`, no `prefixItems`, and nothing beside a `$ref`, which the draft ignores.
///
/// Scenario: Draft 7 `config`s. `pair`, whose `items` lists text and whose `additionalItems`
/// takes integers, holds an expression and then `"x"`. Where `config` takes an expression,
/// `obj`, a `$ref` to a loose object beside `properties` that give `a` an integer, holds an
/// expression at `e` and text at `a`, then text at `a` alone, then a number. `pair`, with a
/// 2020-12 `prefixItems` of text and `items` of integers, holds `"x"` and an expression; and
/// `bare`, which takes no expression and has a `prefixItems` that says it takes one, holds an
/// expression.
///
/// Expected behavior:
/// - one finding at the list's second item, which takes an integer;
/// - `obj` is taken with the expression, and with text at `a` alone, as a run takes both, and
///   the number is refused at `obj`, which takes an object through the `$ref`;
/// - one at `pair/0`, which `items` gives an integer, and then one at `bare/0`, whose manifest
///   leaves it without `x-takes`.
#[test]
fn the_walk_reads_config_in_its_draft() {
    let order = json!({"$expr": "input.order_id"});
    let at = |place: &str| format!("/nodes/1/with/{place}");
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
        [found(
            &at("pair/1"),
            Rule::DoesNotPass,
            &unfit("an integer", "text")
        )]
    );
    let seven = |properties: Value| {
        json!({"config": {
            "$schema": "http://json-schema.org/draft-07/schema#",
            "type": "object",
            "properties": properties,
            "definitions": {"loose": {"type": "object"}},
            "additionalProperties": false
        }})
    };
    let mut referred = seven(json!({"obj": {
        "$ref": "#/definitions/loose",
        "properties": {"a": {"type": "integer"}}
    }}));
    referred["config"]["x-takes"] = json!("expression");
    let referred = |obj: Value| pinged(&json!({"with": {"obj": obj}}), &referred);
    assert!(referred(json!({"e": order, "a": "text"})).is_ok());
    assert!(referred(json!({"a": "text"})).is_ok());
    let object = [found(
        &at("obj"),
        Rule::DoesNotPass,
        &unfit("an object", "a number"),
    )];
    assert_eq!(referred(json!(5)).unwrap_err(), object);
    let listed = seven(json!({
        "pair": {"x-takes": "expression", "prefixItems": [{"type": "string"}], "items": {"type": "integer"}},
        "bare": {"prefixItems": [{"x-takes": "expression"}]}
    }));
    let with = json!({"with": {"pair": ["x", order], "bare": [order]}});
    let takes_none = "This position takes no expression, as the kind's manifest leaves it \
                      without \"x-takes\", and this value is one: write a literal.";
    assert_eq!(
        pinged(&with, &listed).unwrap_err(),
        [
            found(
                &at("pair/0"),
                Rule::DoesNotPass,
                &unfit("an integer", "text")
            ),
            found(&at("bare/0"), Rule::ExpressionNotTaken, takes_none),
        ]
    );
}

/// An expression where the position that holds it takes a literal, and where a keyword that the
/// walk does not reach may give the position a schema that says it takes one, is refused as
/// what this build does not read, naming the keyword: never as a position that takes none.
///
/// Scenario: `note`, with no `x-takes`, holds `{"a": {"$expr": "input.x"}}`, where
/// `patternProperties` may give `a` a schema that takes an expression; where `properties` reach
/// `a/b` through `a`, and `patternProperties` may give `a` one whose `b` takes one; where
/// `properties` give `a` a schema that says nothing and an `allOf` may give it one that takes
/// one; where `dependencies` lists keys alone, which gives no schema, and then where it holds a
/// schema that may give `a` one that takes one; and, in Draft 7, where `note` holds a `$ref` to a
/// schema that takes one, beside an `x-takes` that the draft ignores.
///
/// Expected behavior:
/// - each is refused where the expression stands, `note/a` or `note/a/b`: this build does not
///   read whether the position takes an expression, where `"patternProperties"`, `"allOf"`,
///   `"dependencies"` and `a "$ref" in Draft 7` may give it a schema;
/// - but where `dependencies` lists keys alone, with the manifest's sentence: the position takes
///   none.
#[test]
fn an_expression_where_this_build_does_not_read_x_takes_is_refused_as_such() {
    let inside = json!({"note": {"a": {"$expr": "input.x"}}});
    let unread = |way: &str| {
        format!(
            "This build does not read whether this position takes an expression, where {way} \
             may give it a schema, and this value is one."
        )
    };
    let patterned = json!({"note": {"patternProperties": {"^a": {"x-takes": "expression"}}}});
    let refused = pinged_with(&patterned, &inside);
    let pattern = unread("\"patternProperties\"");
    assert_eq!(
        refused,
        [found("/nodes/1/with/note/a", Rule::NotChecked, &pattern)]
    );
    let deep = json!({"note": {
        "properties": {"a": {"properties": {"b": {}}}},
        "patternProperties": {"^a": {"properties": {"b": {"x-takes": "expression"}}}}
    }});
    let below = json!({"note": {"a": {"b": {"$expr": "input.x"}}}});
    let refused = pinged_with(&deep, &below);
    assert_eq!(
        refused,
        [found("/nodes/1/with/note/a/b", Rule::NotChecked, &pattern)]
    );
    let joined = json!({"note": {"properties": {"a": {}}, "allOf": [{"properties": {"a": {"x-takes": "expression"}}}]}});
    let refused = pinged_with(&joined, &inside);
    assert_eq!(
        refused,
        [found(
            "/nodes/1/with/note/a",
            Rule::NotChecked,
            &unread("\"allOf\"")
        )]
    );
    let keys = json!({"note": {"properties": {"a": {}}, "dependencies": {"a": ["b"]}}});
    let takes_none = "This position takes no expression, as the kind's manifest leaves it without \
                      \"x-takes\", and this value is one: write a literal.";
    assert_eq!(
        pinged_with(&keys, &inside),
        [found(
            "/nodes/1/with/note/a",
            Rule::ExpressionNotTaken,
            takes_none
        )]
    );
    let schema = json!({"note": {
        "properties": {"a": {}},
        "dependencies": {"a": {"properties": {"a": {"x-takes": "expression"}}}}
    }});
    assert_eq!(
        pinged_with(&schema, &inside),
        [found(
            "/nodes/1/with/note/a",
            Rule::NotChecked,
            &unread("\"dependencies\"")
        )]
    );
    let drafted = json!({
        "$schema": "http://json-schema.org/draft-07/schema#",
        "type": "object",
        "properties": {"note": {"$ref": "#/definitions/n", "x-takes": "expression"}},
        "definitions": {"n": {"type": "object", "x-takes": "expression"}},
        "additionalProperties": false
    });
    let refused = pinged(&json!({"with": inside}), &json!({"config": drafted})).unwrap_err();
    let referred = unread("a \"$ref\" in Draft 7");
    assert_eq!(
        refused,
        [found("/nodes/1/with/note/a", Rule::NotChecked, &referred)]
    );
}
