// SPDX-License-Identifier: Apache-2.0
//! What a graph gives of the work of a mounted process's node (manifest §3): each port with whether
//! it closes, its cap and its validator, each message with its own, the deadline, the configuration
//! by its form with the validator of `config`, and the failures that the kind states.

use graphs::{ErrorType, Name};
use kinegraph_check::{Graph, Mounted, Node, Shape};
use serde_json::{Map, Value, json};

use super::{checked_with, packing};
use crate::document::{changed, checked_beside, form, judges_as};
use crate::lock::{pack, projects};

/// Returns the work of the node `pack` of `graph`.
fn mounted(graph: &Graph) -> &Mounted {
    let Some(Shape::Mounted(mounted)) = (graph.node(&Name("pack".to_owned()))).map(Node::shape)
    else {
        panic!("`pack` is no mounted process's node");
    };
    mounted
}

/// Returns a schema of an object that holds, at `key` where it holds it, a value of `kind`, and that
/// says nothing of any other key.
fn holding(key: &str, kind: &str) -> Value {
    json!({"type": "object", "properties": {key: {"type": kind}}})
}

/// A graph gives each port that a mounted process's kind states with whether it closes, the most
/// emissions that a firing makes on it, and the validator of what it emits, in which each position
/// that the manifest leaves to the node takes the node's schema, at whichever port it stands
/// (manifest §3, types §2.1).
///
/// Scenario: `pack` states `parcel_schema`, a text, for a position of `packed`, and `reason_schema`,
/// a whole number, for one of `abandoned`. Of the kind's ports, `abandoned` and `packed` close, and
/// `boxed` does not, with a cap of 20.
///
/// Expected behavior:
/// - the ports are `abandoned`, which closes, of one emission; `boxed`, which does not, of 20; and
///   `packed`, which closes, of one: `failed` is none of them;
/// - the validator of `packed` holds `parcel` to a text, that of `abandoned` holds `reason` to a
///   whole number, and that of `boxed` holds `box` to one.
#[test]
fn a_graph_gives_each_port_of_a_mounted_process_with_its_cap_and_validator() {
    let with = json!({
        "order_id": "o1",
        "parcel_schema": {"type": "string"},
        "reason_schema": {"type": "integer"}
    });
    let graph = checked_with("/nodes/1/with", Some(with)).unwrap();
    let ports = mounted(&graph).ports();
    let given: Vec<(&str, bool, u32)> = (ports.iter())
        .map(|(name, port)| (name.0.as_str(), port.closes(), port.cap().get()))
        .collect();
    assert_eq!(
        given,
        [
            ("abandoned", true, 1),
            ("boxed", false, 20),
            ("packed", true, 1)
        ]
    );
    for (port, key, kind) in [
        ("packed", "parcel", "string"),
        ("abandoned", "reason", "integer"),
        ("boxed", "box", "integer"),
    ] {
        judges_as(
            ports[&Name(port.to_owned())].validator(),
            &format!("/properties/{key}"),
            &json!({"type": kind}),
            &[json!("p1"), json!(1)],
        );
    }
}

/// A field of a node's configuration that two ports of its kind name gives its schema to the
/// position of each (manifest §3).
///
/// Scenario: the position `reason` of `abandoned` names `parcel_schema`, as `parcel` of `packed`
/// does, and `pack` states a text there.
///
/// Expected behavior:
/// - the validator of `packed` holds `parcel` to a text, and that of `abandoned` holds `reason` to
///   one.
#[test]
fn a_schema_that_two_ports_name_by_one_field_is_at_the_position_of_each() {
    let named = "/ports/abandoned/schema/properties/reason/x-stated-by";
    let manifest = changed(pack(), named, Some(json!("parcel_schema")));
    let text = json!({"type": "string"});
    let document = changed(packing(), "/nodes/1/with/parcel_schema", Some(text.clone()));
    let graph = checked_beside(&document, &projects::lock_file(&[manifest])).unwrap();
    for (port, key) in [("packed", "parcel"), ("abandoned", "reason")] {
        judges_as(
            mounted(&graph).ports()[&Name(port.to_owned())].validator(),
            &format!("/properties/{key}"),
            &text,
            &[json!("p1"), json!(1)],
        );
    }
}

/// A graph gives the messages that a mounted process's kind takes, by name, each with the validator
/// of its schema (manifest §3).
///
/// Scenario: `pack` is of the kind whose one message, `hurry`, holds a text `by`.
///
/// Expected behavior:
/// - `hurry` is the one message, and its validator judges as its schema in the manifest.
#[test]
fn a_graph_gives_each_message_of_a_mounted_process_with_its_validator() {
    let graph = checked_with("/nodes/1/label", Some(json!("Pack it"))).unwrap();
    let messages: Vec<_> = mounted(&graph).messages().collect();
    let [(name, validator)] = messages[..] else {
        panic!("the kind takes one message");
    };
    assert_eq!(name.0, "hurry");
    let schema = &pack()["messages"]["hurry"];
    judges_as(
        validator,
        "",
        schema,
        &[json!({"by": "noon"}), json!({}), json!({"by": 1})],
    );
}

/// A graph gives the deadline of a mounted process's node: its own `timeout_seconds`, else its
/// kind's, which the kind's manifest always states (document §2, manifest §3).
///
/// Scenario: `pack` states no `timeout_seconds`, and then 60; its kind states 259,200.
///
/// Expected behavior:
/// - the deadline is the kind's, and then the node's.
#[test]
fn the_deadline_of_a_mounted_process_s_node_is_its_own_else_its_kind_s() {
    let deadline = |timeout: &str, value: Value| {
        let graph = checked_with(timeout, Some(value)).unwrap();
        mounted(&graph).manifested().timeout_seconds().get()
    };
    assert_eq!(deadline("/nodes/1/label", json!("Pack it")), 259_200);
    assert_eq!(deadline("/nodes/1/timeout_seconds", json!(60)), 60);
}

/// A graph gives the configuration of a mounted process's node, each field by its form, with the
/// validator of its kind's `config`, and the failures that the kind states, as it gives an effect's.
///
/// Scenario: `pack` writes an expression in `order_id` and a schema in `parcel_schema`; its kind
/// states the failure `shop.floor_closed`, whose `details` hold a text `opens`.
///
/// Expected behavior:
/// - `order_id` is an expression and `parcel_schema` a literal;
/// - the validator of `config` judges `order_id` as a text;
/// - `shop.floor_closed` is the one stated failure, and the validator of its `details` judges `opens`
///   as a text.
#[test]
fn a_graph_gives_the_configuration_and_the_failures_of_a_mounted_process() {
    let schema = json!({"type": "string"});
    let graph = checked_with("/nodes/1/with/parcel_schema", Some(schema.clone())).unwrap();
    let manifested = mounted(&graph).manifested();
    let forms: Map<String, Value> = (manifested.configuration().iter())
        .map(|(field, formed)| (field.clone(), form(formed)))
        .collect();
    assert_eq!(
        Value::Object(forms),
        json!({"order_id": {"expression": "input.order_id"}, "parcel_schema": {"literal": schema}})
    );
    let values = [json!("o1"), json!(1)];
    judges_as(
        manifested.config_validator(),
        "/properties/order_id",
        &schema,
        &values,
    );
    let closed = ErrorType("shop.floor_closed".to_owned());
    let stated: Vec<&ErrorType> = manifested.error_types().collect();
    assert_eq!(stated, [&closed]);
    let details = manifested.details_validator(&closed).unwrap();
    let values = [json!({"opens": "noon"}), json!({"opens": 1})];
    judges_as(details, "", &holding("opens", "string"), &values);
}
