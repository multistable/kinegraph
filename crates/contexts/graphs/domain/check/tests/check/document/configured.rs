// SPDX-License-Identifier: Apache-2.0
//! What an effect gives the machine of its kind and its configuration: each field of its
//! configuration by its form, as its position's `x-takes` says (manifest §2, document §4), the
//! schema of its kind's `config`, the failures that its kind states (errors §4), and the
//! validators that the check read its kind's schemas with.

use graphs::ErrorType;
use kinegraph_check::Effect;
use serde_json::{Value, json};
use validator::Validator;

use crate::document::{checked_beside, effect, form, found, pinged};

/// Returns each field of `effect`'s configuration, by name, with its form: `{"expression": text}`
/// or `{"literal": value}`.
fn forms(effect: &Effect) -> Vec<(String, Value)> {
    effect
        .configuration()
        .iter()
        .map(|(field, formed)| (field.clone(), form(formed)))
        .collect()
}

/// Returns where in its schema each keyword stands that `value` does not meet, by `validator`.
fn unmet(validator: &Validator, value: &Value) -> Vec<String> {
    (validator.unmet(value).iter())
        .map(|unmet| unmet.keyword_at.as_str().to_owned())
        .collect()
}

/// Returns the effect `ping` of the graph of a start and a node of `shop.ping@1` that writes
/// `with`, beside a manifest whose `config` is `config` and whose `main` emits what `main` says.
fn pinged_with(with: &Value, config: &Value, main: &Value) -> Effect {
    let manifest = json!({"config": config, "ports": {"main": {"schema": main}}});
    let graph = pinged(&json!({"with": with}), &manifest).unwrap();
    effect(&graph, "ping").clone()
}

/// Each field of an effect's configuration is given by its form: an expression where its
/// position takes one, and a literal where it takes none, by name and not in the order written.
///
/// Scenario: the kind's `config` declares `order_id`, which takes an expression, `cents`, which
/// takes one, and `reply`, an object's schema that `x-stated-by` names in `main`; the node
/// writes `reply`, then `order_id`, and leaves out `cents`.
///
/// Expected behavior:
/// - `order_id` is the expression `input.order_id`, its text as written, and `reply` the literal
///   schema, in that order, by name;
/// - `cents` is not there.
#[test]
fn an_effect_gives_each_field_of_its_configuration_by_its_form() {
    let config = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "order_id": {"type": "string", "x-takes": "expression"},
            "cents": {"type": "integer", "x-takes": "expression"},
            "reply": {"type": "object"}
        }
    });
    let main = json!({"type": "object", "properties": {"reply": {"x-stated-by": "reply"}}});
    let with = json!({"reply": {"type": "string"}, "order_id": {"$expr": "input.order_id"}});
    let ping = pinged_with(&with, &config, &main);
    let given = [
        (
            "order_id".to_owned(),
            json!({"expression": "input.order_id"}),
        ),
        ("reply".to_owned(), json!({"literal": {"type": "string"}})),
    ];
    assert_eq!(forms(&ping), given);
}

/// `x-takes` on `config` itself covers each of its fields, and a field's own says what holds at
/// its position.
///
/// Scenario: the kind's `config` says `x-takes: expression`, and declares `order_id`, which says
/// nothing of its own, and `note`, which says `x-takes: expression` again; the node writes an
/// expression in each.
///
/// Expected behavior:
/// - both are given as expressions, each with its text.
#[test]
fn x_takes_on_config_covers_each_field_and_a_field_s_own_says_again() {
    let config = json!({
        "type": "object",
        "x-takes": "expression",
        "additionalProperties": false,
        "properties": {
            "order_id": {"type": "string"},
            "note": {"type": "string", "x-takes": "expression"}
        }
    });
    let with = json!({"order_id": {"$expr": "input.order_id"}, "note": {"$expr": "input.note"}});
    let ping = pinged_with(&with, &config, &json!({"type": "object"}));
    let given = [
        ("note".to_owned(), json!({"expression": "input.note"})),
        (
            "order_id".to_owned(),
            json!({"expression": "input.order_id"}),
        ),
    ];
    assert_eq!(forms(&ping), given);
}

/// A field's own `x-takes` holds over `config`'s: what the field's position says is what the
/// check judges the field by.
///
/// Scenario: the kind's `config` says `x-takes: expression`, and declares `note`, a text that
/// says `x-takes: template` of its own; the node writes the expression `{"$expr": "a"}` in
/// `note`.
///
/// Expected behavior:
/// - the one finding, at `/nodes/1/with/note`, that this build does not check what a position
///   that takes a template holds: the field is judged by its own `x-takes`, not taken as an
///   expression by `config`'s.
#[test]
fn a_field_s_own_x_takes_holds_over_config_s() {
    let config = json!({
        "type": "object",
        "x-takes": "expression",
        "additionalProperties": false,
        "properties": {"note": {"type": "string", "x-takes": "template"}}
    });
    let manifest = json!({"config": config});
    let refused = pinged(&json!({"with": {"note": {"$expr": "a"}}}), &manifest).unwrap_err();
    let message = "This build does not check what a position that takes a \"template\" holds.";
    assert_eq!(refused, [found("/nodes/1/with/note", message)]);
}

/// An effect gives its kind's `config` as the manifest writes it, which its configuration is held
/// to with its reads resolved (types §2.5).
///
/// Scenario: the kind's `config` declares `order_id`, which takes an expression, and requires
/// it; the node writes an expression there.
///
/// Expected behavior:
/// - the effect's config schema is the manifest's `config`, its `x-takes` kept, and not the
///   schema of `main`.
#[test]
fn an_effect_gives_its_kind_s_config_schema_as_written() {
    let config = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {"order_id": {"type": "string", "x-takes": "expression"}},
        "required": ["order_id"]
    });
    let with = json!({"order_id": {"$expr": "input.order_id"}});
    let ping = pinged_with(&with, &config, &json!({"type": "object"}));
    assert_eq!(ping.config_schema(), config.as_object().unwrap());
}

/// An effect gives the failures that its kind's manifest states, each by its error type, with its
/// description and the schema of its details where it states one.
///
/// Scenario: the manifest of `shop.ping@1` states `shop.busy`, with a description alone, and
/// `shop.full`, with a description and the schema of an object's details.
///
/// Expected behavior:
/// - both are given, by error type, each with what the manifest states of it; `shop.busy` has no
///   details.
#[test]
fn an_effect_gives_the_failures_that_its_kind_states() {
    let details = json!({"type": "object", "properties": {"left": {"type": "integer"}}});
    let failures = json!({
        "shop.full": {"description": "The desk is full.", "details": details},
        "shop.busy": {"description": "The desk is closed."}
    });
    let graph = pinged(&json!({}), &json!({"failures": failures})).unwrap();
    let given: Vec<(&str, &str, Option<Value>)> = effect(&graph, "ping")
        .failures()
        .iter()
        .map(|(ErrorType(error_type), failure)| {
            let details = failure.details.clone().map(Value::Object);
            (error_type.as_str(), failure.description.as_str(), details)
        })
        .collect();
    let stated = [
        ("shop.busy", "The desk is closed.", None),
        ("shop.full", "The desk is full.", Some(details)),
    ];
    assert_eq!(given, stated);
}

/// A start and an effect whose `config` declares no field, on a node that writes no `with`,
/// check into a graph: the first document that a machine runs.
///
/// Scenario: the document of a start and a node of `shop.ping@1`, one edge between them, is
/// checked beside a lock file that holds the manifest of `shop.ping@1`, whose `config` is an
/// exact object of no field.
///
/// Expected behavior:
/// - it is a graph of the two nodes, `start` the one trigger;
/// - `ping` is an effect, with no configuration and the ports `main` and `error`.
#[test]
fn a_start_and_an_effect_of_no_configuration_check_into_a_graph() {
    let graph = pinged(&json!({}), &json!({})).unwrap();
    let triggers: Vec<&str> = graph.triggers().map(|node| node.id().0.as_str()).collect();
    assert_eq!(triggers, ["start"]);
    assert!(effect(&graph, "ping").configuration().is_empty());
    let ports: Vec<&str> = graph.nodes()[1]
        .ports()
        .iter()
        .map(|port| port.0.as_str())
        .collect();
    assert_eq!(ports, ["main", "error"]);
}

/// An effect gives the validators that the check read its kind's schemas with, once: its
/// `config`'s; its `main`'s, with the schema that the node states put in; and the `details` of
/// each failure that states them.
///
/// Scenario: the kind's `config` declares `data_schema`, an object, to which `main` leaves the
/// position `data`; the kind states `shop.full`, with details of an integer `left`, and
/// `shop.busy`, with none; the node states `{"type": "integer"}` for `data`.
///
/// Expected behavior:
/// - `config`'s validator refuses a field `x`, by `additionalProperties`, and takes `{}`;
/// - `main`'s refuses a `data` of text, by the node's `type`, and takes a `data` of 1;
/// - the details of `shop.full` refuse a `left` of text and take one of 1; `shop.busy`, of no
///   details, and `shop.none`, which the kind does not state, give none.
#[test]
fn an_effect_gives_the_validators_of_its_kind_s_schemas() {
    let config = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {"data_schema": {"type": "object"}}
    });
    let main = json!({"type": "object", "properties": {"data": {"x-stated-by": "data_schema"}}});
    let details = json!({"type": "object", "properties": {"left": {"type": "integer"}}});
    let failures = json!({
        "shop.full": {"description": "The desk is full.", "details": details},
        "shop.busy": {"description": "The desk is closed."}
    });
    let manifest =
        json!({"config": config, "ports": {"main": {"schema": main}}, "failures": failures});
    let with = json!({"with": {"data_schema": {"type": "integer"}}});
    let graph = pinged(&with, &manifest).unwrap();
    let ping = effect(&graph, "ping");
    let config = ping.config_validator();
    assert_eq!(unmet(config, &json!({"x": 1})), ["/additionalProperties"]);
    assert_eq!(unmet(config, &json!({})), [""; 0]);
    let main = ping.main_validator();
    assert_eq!(
        unmet(main, &json!({"data": "a"})),
        ["/properties/data/type"]
    );
    assert_eq!(unmet(main, &json!({"data": 1})), [""; 0]);
    let full = ping.details_validator(&ErrorType("shop.full".to_owned()));
    assert_eq!(
        unmet(full.unwrap(), &json!({"left": "a"})),
        ["/properties/left/type"]
    );
    assert_eq!(unmet(full.unwrap(), &json!({"left": 1})), [""; 0]);
    for none in ["shop.busy", "shop.none"] {
        assert!(
            ping.details_validator(&ErrorType(none.to_owned()))
                .is_none(),
            "{none}"
        );
    }
}

/// The nodes of one kind share the validators that the check read its schemas with, once: none
/// is read again for a node.
///
/// Scenario: a start and two nodes of `shop.ping@1`, `ping` and `pong`, beside a manifest whose
/// `main` leaves no position to a node and that states `shop.full`, with details.
///
/// Expected behavior:
/// - `config`'s validator, `main`'s and that of the details of `shop.full` are each one
///   validator, the same for both nodes.
#[test]
fn the_nodes_of_one_kind_share_its_validators() {
    let manifest = json!({
        "manifest": 1,
        "kind": "shop.ping",
        "version": "1",
        "shape": "effect",
        "description": "Ping a desk.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}},
        "failures": {"shop.full": {"description": "The desk is full.", "details": {"type": "object"}}}
    });
    let lock_file = crate::lock::checked(&json!({"lock": 1, "kinds": [manifest]})).unwrap();
    let document = json!({
        "kinegraph": 1,
        "name": "pings",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "ping", "kind": "shop.ping@1"},
            {"id": "pong", "kind": "shop.ping@1"}
        ],
        "edges": [{"from": "start", "to": "ping"}, {"from": "start", "to": "pong"}]
    });
    let graph = checked_beside(&document, &lock_file).unwrap();
    let (first, second) = (effect(&graph, "ping"), effect(&graph, "pong"));
    assert!(std::ptr::eq(
        first.config_validator(),
        second.config_validator()
    ));
    assert!(std::ptr::eq(
        first.main_validator(),
        second.main_validator()
    ));
    let full = ErrorType("shop.full".to_owned());
    let details = [first, second].map(|effect| effect.details_validator(&full).unwrap());
    assert!(std::ptr::eq(details[0], details[1]));
}
