// SPDX-License-Identifier: Apache-2.0
//! What a graph gives of each node's work, by its shape: a trigger's event, a transform's value,
//! a choice's cases, default and mode, a wait's length, and an effect's `retry` and
//! `timeout_seconds` resolved once, the schema of its `main` and its configuration.

use std::num::NonZeroU32;

use graphs::{Exhausted, Name};
use kinegraph_check::{
    Choice, DurationSeconds, Effect, Graph, LockFile, Mode, Shape, Transform, Trigger, Wait,
};
use serde_json::{Value, json};

use crate::document::{changed, checked, checked_beside, document};

/// Returns the name of a node or a port.
fn name(name: &str) -> Name {
    Name(name.to_owned())
}

/// Returns the shape of the node of `id` in `graph`.
fn shape<'g>(graph: &'g Graph, id: &str) -> &'g Shape {
    graph.node(&name(id)).unwrap().shape()
}

/// Returns the trigger of the node of `id` in `graph`.
fn trigger<'g>(graph: &'g Graph, id: &str) -> &'g Trigger {
    let Shape::Trigger(trigger) = shape(graph, id) else {
        panic!("{id} is no trigger");
    };
    trigger
}

/// Returns the transform of the node of `id` in `graph`.
fn transform<'g>(graph: &'g Graph, id: &str) -> &'g Transform {
    let Shape::Transform(transform) = shape(graph, id) else {
        panic!("{id} is no transform");
    };
    transform
}

/// Returns the choice of the node of `id` in `graph`.
fn choice<'g>(graph: &'g Graph, id: &str) -> &'g Choice {
    let Shape::Choice(choice) = shape(graph, id) else {
        panic!("{id} is no choice");
    };
    choice
}

/// Returns the wait of the node of `id` in `graph`.
fn wait<'g>(graph: &'g Graph, id: &str) -> &'g Wait {
    let Shape::Wait(wait) = shape(graph, id) else {
        panic!("{id} is no wait");
    };
    wait
}

/// Returns the effect of the node of `id` in `graph`.
fn effect<'g>(graph: &'g Graph, id: &str) -> &'g Effect {
    let Shape::Effect(effect) = shape(graph, id) else {
        panic!("{id} is no effect");
    };
    effect
}

/// Returns the graph of a start and a node of `shop.ping@1`, whose node states `node` beside
/// its kind and whose manifest states `manifest` beside its own fields, each an object of fields
/// to add.
fn pinged(node: &Value, manifest: &Value) -> Graph {
    let mut ping = json!({"id": "ping", "kind": "shop.ping@1"});
    ping.as_object_mut()
        .unwrap()
        .extend(node.as_object().unwrap().clone());
    let mut stated = json!({
        "manifest": 1,
        "kind": "shop.ping",
        "version": "1",
        "shape": "effect",
        "description": "Ping a desk.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object", "required": ["pong"]}}}
    });
    stated
        .as_object_mut()
        .unwrap()
        .extend(manifest.as_object().unwrap().clone());
    let document = json!({
        "kinegraph": 1,
        "name": "pings",
        "nodes": [{"id": "start", "kind": "on_start@1"}, ping],
        "edges": [{"from": "start", "to": "ping"}]
    });
    let lock_file = json!({"lock": 1, "kinds": [stated]});
    let lock_file: LockFile = crate::lock::checked(&lock_file).unwrap();
    checked_beside(&document, &lock_file).unwrap()
}

/// Each node of kinegraph's own kinds gives its work by its shape, each value that may be an
/// expression or a guard as the document writes it.
///
/// Scenario: the document of a start, a transform, a switch, a wait and a transform is checked;
/// then the start is given an `event_schema` and an `input_mapping`, the first transform a
/// `value_schema`, the switch the mode `all_matches` and two cases, `small` and then `large`,
/// against the order of their names, and the wait a length worked out by an expression.
///
/// Expected behavior:
/// - the start is a trigger of no event schema and no mapping, and then of those written;
/// - the first transform's value is its expression as written, of no schema, and then of the
///   schema written; the last one's value is `true`;
/// - the switch's cases are its one case, `large`, with its guard as written, its default port
///   `small` and its mode `first_match`, which it leaves out, and then `all_matches`, with its
///   two cases in the order written, `small` first;
/// - the wait lasts 86,400 seconds, and then the expression as written.
#[test]
fn each_of_kinegraph_s_own_kinds_gives_its_work_by_its_shape() {
    let graph = checked(&document()).unwrap();
    assert_eq!(trigger(&graph, "start").event_schema(), None);
    assert_eq!(trigger(&graph, "start").input_mapping(), None);
    let amount = transform(&graph, "amount");
    assert_eq!(amount.value(), &json!({"$expr": "input.cents"}));
    assert_eq!(amount.value_schema(), None);
    assert_eq!(transform(&graph, "done").value(), &json!(true));
    let route = choice(&graph, "route");
    let guard = json!({"$expr": "steps.amount.output.value > 100"});
    let cases: Vec<(&Name, &Value)> = route
        .cases()
        .iter()
        .map(|case| (case.port(), case.when()))
        .collect();
    assert_eq!(cases, [(&name("large"), &guard)]);
    assert_eq!(route.default_port(), Some(&name("small")));
    assert_eq!(route.mode(), Mode::FirstMatch);
    let day = NonZeroU32::new(86_400).unwrap();
    assert_eq!(
        wait(&graph, "hold").duration_seconds(),
        &DurationSeconds::Literal(day)
    );
    let schema = json!({"type": "object"});
    let mapping = json!({"order_id": {"$expr": "event.order_id"}});
    let document = changed(document(), "/nodes/0/with", Some(json!({})));
    let document = changed(document, "/nodes/0/with/event_schema", Some(schema.clone()));
    let document = changed(
        document,
        "/nodes/0/with/input_mapping",
        Some(mapping.clone()),
    );
    let document = changed(document, "/nodes/1/with/value_schema", Some(schema.clone()));
    let document = changed(document, "/nodes/2/with/mode", Some(json!("all_matches")));
    let small = json!({"$expr": "steps.amount.output.value <= 100"});
    let cases = json!([{"port": "small", "when": small}, {"port": "large", "when": guard}]);
    let document = changed(document, "/nodes/2/with/cases", Some(cases));
    let seconds = json!({"$expr": "input.seconds"});
    let at = "/nodes/3/with/duration_seconds";
    let document = changed(document, at, Some(seconds.clone()));
    let graph = checked(&document).unwrap();
    assert_eq!(trigger(&graph, "start").event_schema(), schema.as_object());
    assert_eq!(trigger(&graph, "start").input_mapping(), Some(&mapping));
    assert_eq!(
        transform(&graph, "amount").value_schema(),
        schema.as_object()
    );
    let route = choice(&graph, "route");
    assert_eq!(route.mode(), Mode::AllMatches);
    let cases: Vec<(&Name, &Value)> = route
        .cases()
        .iter()
        .map(|case| (case.port(), case.when()))
        .collect();
    assert_eq!(cases, [(&name("small"), &small), (&name("large"), &guard)]);
    assert_eq!(
        wait(&graph, "hold").duration_seconds(),
        &DurationSeconds::Expression(seconds)
    );
}

/// An effect's node gives its work by its kind's manifest: its `retry` and `timeout_seconds`
/// resolved, the schema of `main`, which leaves no position to the node, as the manifest writes
/// it, and its configuration as written.
///
/// Scenario: a start and a node of `shop.ping@1` that states no `retry`, no `timeout_seconds`
/// and no `with`, beside a manifest that states none of them either; then the node is given a
/// configuration of no field.
///
/// Expected behavior:
/// - each field of the retry is document §2's: 3 attempts, 1 second, a factor of 2, `fail`,
///   and 259,200 seconds; `timeout_seconds` is 60;
/// - the schema of `main` is the manifest's; the configuration is none, and then the empty
///   object written.
#[test]
fn an_effect_gives_its_work_by_its_kind_s_manifest() {
    let graph = pinged(&json!({}), &json!({}));
    let ping = effect(&graph, "ping");
    let retry = ping.retry();
    assert_eq!(
        (
            retry.attempts().get(),
            retry.first_seconds(),
            retry.factor()
        ),
        (3, 1.0, 2.0)
    );
    assert_eq!(
        (retry.exhausted(), retry.hold_seconds()),
        (Exhausted::Fail, 259_200)
    );
    assert_eq!(ping.timeout_seconds().get(), 60);
    let schema = json!({"type": "object", "required": ["pong"]});
    assert_eq!(ping.main_schema(), schema.as_object().unwrap());
    assert_eq!(ping.with(), None);
    let graph = pinged(&json!({"with": {}}), &json!({}));
    assert_eq!(effect(&graph, "ping").with(), Some(&serde_json::Map::new()));
}

/// Each position of `main`'s schema that the manifest leaves to the node is the schema that the
/// node's field holds, or `{}`, the schema of `unknown`, where the node leaves the field out;
/// a node's own schema is not walked, and every other position stays as written (manifest §3,
/// types §2.1).
///
/// Scenario: `main` emits an object whose `data` is stated by `data_schema`, whose `list` holds
/// items stated by `item_schema`, whose `rest` is stated by `rest_schema`, and whose `plain` is
/// text; the node writes `data_schema`, a schema that itself says `x-stated-by`, and
/// `item_schema`, and leaves out `rest_schema`. Then `main`'s whole schema is stated by
/// `data_schema`, and the node writes that field alone.
///
/// Expected behavior:
/// - `data` is the node's schema as written, its own `x-stated-by` in it; the items are the
///   node's; `rest` is `{}`; `plain`, `list`'s `type` and `required` are the manifest's;
/// - then the whole schema is the node's.
#[test]
fn a_position_that_the_node_states_is_the_node_s_schema() {
    let field = json!({"type": "object"});
    let config = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {"data_schema": field, "item_schema": field, "rest_schema": field}
    });
    let main = json!({
        "type": "object",
        "properties": {
            "data": {"x-stated-by": "data_schema"},
            "list": {"type": "array", "items": {"x-stated-by": "item_schema"}},
            "rest": {"x-stated-by": "rest_schema"},
            "plain": {"type": "string"}
        },
        "required": ["data"]
    });
    let own = json!({"type": "object", "properties": {"inner": {"x-stated-by": "other"}}});
    let with = json!({"data_schema": own, "item_schema": {"type": "integer"}});
    let manifest = json!({"config": config, "ports": {"main": {"schema": main}}});
    let graph = pinged(&json!({"with": with}), &manifest);
    let resolved = json!({
        "type": "object",
        "properties": {
            "data": own,
            "list": {"type": "array", "items": {"type": "integer"}},
            "rest": {},
            "plain": {"type": "string"}
        },
        "required": ["data"]
    });
    assert_eq!(
        effect(&graph, "ping").main_schema(),
        resolved.as_object().unwrap()
    );
    let whole = json!({"x-stated-by": "data_schema"});
    let manifest = changed(manifest, "/ports/main/schema", Some(whole));
    let graph = pinged(&json!({"with": {"data_schema": own}}), &manifest);
    assert_eq!(
        effect(&graph, "ping").main_schema(),
        own.as_object().unwrap()
    );
}

/// Each field of an effect's `retry`, and its `timeout_seconds`, is the node's where the node
/// states it, else the manifest's where the manifest states it, else document §2's.
///
/// Scenario: for each of `attempts`, `first_seconds`, `factor`, `exhausted`, `hold_seconds` and
/// `timeout_seconds`, a node of `shop.ping@1` and its manifest both state it, each its own
/// value; only the manifest states it; and neither does. `exhausted`, of two names, has two
/// rows: the node's `hold` beside the manifest's `fail`, and the node's `fail` beside the
/// manifest's `hold`, so that the node's, the manifest's and the page's each differ where read.
///
/// Expected behavior:
/// - where both state it, the node's; where only the manifest does, the manifest's; where
///   neither does, document §2's: 3, 1, 2, `fail`, 259,200 and 60.
#[test]
fn each_field_is_the_node_s_else_the_manifest_s_else_the_document_page_s() {
    type Read = fn(&Effect) -> Value;
    let exhausted: Read = |effect| {
        json!(match effect.retry().exhausted() {
            Exhausted::Fail => "fail",
            Exhausted::Hold => "hold",
        })
    };
    let table: [(&str, Value, Value, Value, Read); 7] = [
        ("attempts", json!(5), json!(4), json!(3), |effect| {
            json!(effect.retry().attempts())
        }),
        (
            "first_seconds",
            json!(0.5),
            json!(1.5),
            json!(1.0),
            |effect| json!(effect.retry().first_seconds()),
        ),
        ("factor", json!(3.0), json!(1.5), json!(2.0), |effect| {
            json!(effect.retry().factor())
        }),
        (
            "exhausted",
            json!("hold"),
            json!("fail"),
            json!("fail"),
            exhausted,
        ),
        (
            "exhausted",
            json!("fail"),
            json!("hold"),
            json!("fail"),
            exhausted,
        ),
        (
            "hold_seconds",
            json!(120),
            json!(600),
            json!(259_200),
            |effect| json!(effect.retry().hold_seconds()),
        ),
        (
            "timeout_seconds",
            json!(30),
            json!(90),
            json!(60),
            |effect| json!(effect.timeout_seconds()),
        ),
    ];
    for (field, node, manifest, left_out, read) in table {
        let stated = |value: &Value| {
            if field == "timeout_seconds" {
                json!({field: value})
            } else {
                json!({"retry": {field: value}})
            }
        };
        let both = pinged(&stated(&node), &stated(&manifest));
        assert_eq!(read(effect(&both, "ping")), node, "{field}: both");
        let only = pinged(&json!({}), &stated(&manifest));
        assert_eq!(
            read(effect(&only, "ping")),
            manifest,
            "{field}: the manifest"
        );
        let neither = pinged(&json!({}), &json!({}));
        assert_eq!(read(effect(&neither, "ping")), left_out, "{field}: neither");
    }
    let both = pinged(
        &json!({"retry": {"factor": 3}}),
        &json!({"retry": {"attempts": 4}}),
    );
    let retry = effect(&both, "ping").retry();
    assert_eq!((retry.attempts().get(), retry.factor()), (4, 3.0));
}
