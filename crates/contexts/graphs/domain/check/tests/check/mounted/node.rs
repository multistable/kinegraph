// SPDX-License-Identifier: Apache-2.0
//! What the check takes and refuses of a node of a mounted process: the port that an edge leaves it
//! by (manifest §3, foundations §2.3), its `retry`, `timeout_seconds` and `connection` (document
//! §2), its configuration (manifest §2), and what that configuration reads (document §4).

use graphs::{Name, Rule};
use kinegraph_check::{Node, Shape};
use serde_json::json;

use super::{checked_with, found_with, packing};
use crate::document::{changed, checked_beside, form, found};
use crate::lock::{pack, projects};
use crate::reads::{SECRET_ELSEWHERE, expr, no_path};

/// A node of a mounted process has the ports that its kind's manifest states and `failed`, which
/// its shape gives it, and no port `error`; an edge on `failed` needs no `on_error: continue`
/// (manifest §3, foundations §2.3).
///
/// Scenario: the document whose edges leave `pack` by `packed`, by `abandoned` and by `failed`, and
/// whose `pack` states no `on_error`, is checked beside the manifest of `shop.pack@1`, whose port
/// `boxed` does not close and is left by no edge.
///
/// Expected behavior:
/// - it is a graph, whose reader after `failed` reads what `pack` emitted there, and whose `pack`
///   is a mounted process's node of `shop.pack` at version `1`;
/// - its ports are `abandoned`, `boxed`, `packed` and `failed`.
#[test]
fn a_node_of_a_mounted_process_has_its_manifest_s_ports_and_failed() {
    let graph = checked_beside(&packing(), &projects::lock_file(&[pack()])).unwrap();
    let node = graph.node(&Name("pack".to_owned())).unwrap();
    assert_eq!(
        (node.kind().0.as_str(), node.version().0.as_str()),
        ("shop.pack", "1")
    );
    assert!(matches!(node.shape(), Shape::Mounted(_)));
    let ports: Vec<&str> = node.ports().iter().map(|port| port.0.as_str()).collect();
    assert_eq!(ports, ["abandoned", "boxed", "packed", "failed"]);
}

/// An edge leaves a mounted process by a port that closes or by `failed`: one that names no port of
/// the node is refused, and one on a port that does not close, which opens a region (foundations
/// §2.1), is refused as not checked. An edge that names no port leaves `main`, which is the node's
/// only where its kind states it (document §3).
///
/// Scenario: the edge on `packed` leaves by `error`; by `shipped`; by no port that it names; and by
/// `boxed`, which does not close. The edge on `error` is checked again with a guard that reads
/// `steps.pack.output`, and the edge that names no port beside a manifest that has a closing port
/// `main` in the place of `packed`.
///
/// Expected behavior:
/// - the first two are refused at the edge's port, and the third at the edge, each with the port
///   and the ports that the node has, and with nothing said of the read of `steps.pack.output` after
///   it, or in the guard of the edge on `error`;
/// - the fourth is refused at the edge's port as not checked, with the port;
/// - beside the port `main`, the edge that names none is taken.
#[test]
fn an_edge_leaves_a_mounted_process_by_a_port_that_closes_or_by_failed() {
    let at = "/edges/1/port";
    let none = |port: &str| {
        format!(
            "The node it leaves has no port \"{port}\", and its ports are \"abandoned\", \"boxed\", \
             \"packed\", \"failed\"."
        )
    };
    for port in ["error", "shipped"] {
        let refused = found(at, Rule::UnknownReference, &none(port));
        assert_eq!(found_with(at, json!(port)), [refused]);
    }
    let guarded = json!({"from": "pack", "port": "error", "to": "sent", "when": expr("steps.pack.output.parcel = 1")});
    let refused = found(at, Rule::UnknownReference, &none("error"));
    assert_eq!(found_with("/edges/1", guarded), [refused]);
    let left_out = checked_with(at, None).unwrap_err();
    let refused = found("/edges/1", Rule::UnknownReference, &none("main"));
    assert_eq!(left_out, [refused]);
    let says = "This build does not check an edge that leaves \"boxed\", a port that does not close, \
                and so opens a region.";
    let refused = found(at, Rule::NotChecked, says);
    assert_eq!(found_with(at, json!("boxed")), [refused]);

    let main = pack()["ports"]["packed"].clone();
    let manifest = changed(pack(), "/ports/packed", None);
    let manifest = changed(manifest, "/ports/main", Some(main));
    let manifest = changed(manifest, "/examples", None);
    let document = changed(packing(), at, None);
    assert!(checked_beside(&document, &projects::lock_file(&[manifest])).is_ok());
}

/// A node of a mounted process takes no `retry`, since its work is tried once (document §2, §7),
/// and takes `timeout_seconds` and `on_error` as an effect's node does; its `connection`, and its
/// kind's, is refused as not checked.
///
/// Scenario: `pack` states a `retry` of the form that an effect's node takes; a `timeout_seconds`
/// of 0, and one of 60; an `on_error` of `continue`; and a `connection`. The document is checked
/// too beside a manifest that states `connection`.
///
/// Expected behavior:
/// - the `retry` is refused at it, with why;
/// - the `timeout_seconds` of 0 is refused at it, and the one of 60 and the `on_error` are taken;
/// - the node's `connection` is refused as not checked at it, and the manifest's at the node's
///   kind.
#[test]
fn a_node_of_a_mounted_process_takes_no_retry_and_the_rest_as_an_effect_s() {
    let refused =
        |field: &str, rule: Rule, says: &str| [found(&format!("/nodes/1/{field}"), rule, says)];
    let says = "A node of \"shop.pack@1\" takes no \"retry\", since its kind's work is tried once.";
    let retry = found_with("/nodes/1/retry", json!({"attempts": 1}));
    assert_eq!(retry, refused("retry", Rule::FieldNotTaken, says));
    let says = "\"timeout_seconds\" is a whole number of seconds from 1 to 4,294,967,295, and this \
                value is not one.";
    let timeout = found_with("/nodes/1/timeout_seconds", json!(0));
    assert_eq!(timeout, refused("timeout_seconds", Rule::OutOfBounds, says));
    assert_eq!(found_with("/nodes/1/timeout_seconds", json!(60)), []);
    assert_eq!(found_with("/nodes/1/on_error", json!("continue")), []);
    let says = "This build does not check \"connection\".";
    let connection = found_with("/nodes/1/connection", json!("floor"));
    assert_eq!(connection, refused("connection", Rule::NotChecked, says));

    let connected = changed(pack(), "/connection", Some(json!("required")));
    let says =
        "This build does not check \"connection\", which the manifest of \"shop.pack@1\" states.";
    assert_eq!(
        checked_beside(&packing(), &projects::lock_file(&[connected])).unwrap_err(),
        refused("kind", Rule::NotChecked, says)
    );
}

/// The configuration of a mounted process's node is held to its kind's `config` as an effect's is:
/// its fields, the form that each position takes, each literal, and each schema that it states for
/// a position of a port (manifest §2, §3).
///
/// Scenario: `pack`'s `order_id` is a literal text, and then a number; `order_id` is left out;
/// `pack` states a field `x`; its `reason_schema`, which `config` leaves without `x-takes`, is an
/// expression; and `reason_schema`, which states a position of `abandoned`, is a schema that the
/// validator does not read.
///
/// Expected behavior:
/// - the literal text is taken;
/// - each of the others is refused once: the number at `order_id`, the field left out at `with`,
///   and each of the rest at its own field, or inside it.
#[test]
fn the_configuration_of_a_mounted_process_s_node_is_held_to_config() {
    let at = |field: &str| format!("/nodes/1/with/{field}");
    assert_eq!(found_with(&at("order_id"), json!("o1")), []);
    let expression = json!({"$expr": "input.reason"});
    let unread = json!({"type": "words"});
    let refused = [
        checked_with(&at("order_id"), Some(json!(5))),
        checked_with(&at("order_id"), None),
        checked_with(&at("x"), Some(json!(1))),
        checked_with(&at("reason_schema"), Some(expression)),
        checked_with(&at("reason_schema"), Some(unread)),
    ]
    .map(|checked| {
        let findings = checked.unwrap_err();
        let places: Vec<(String, Rule)> = (findings.into_iter())
            .map(|(at, rule, _)| (at, rule))
            .collect();
        places
    });
    let one = |at: &str, rule: Rule| vec![(at.to_owned(), rule)];
    assert_eq!(
        refused,
        [
            one(&at("order_id"), Rule::DoesNotPass),
            one("/nodes/1/with", Rule::FieldNotStated),
            one(&at("x"), Rule::FieldNotTaken),
            one(&at("reason_schema"), Rule::ExpressionNotTaken),
            one(&at("reason_schema/type"), Rule::SchemaUnread),
        ]
    );
}

/// The configuration of a mounted process's node reads what an effect's may (document §4, §7): a
/// node before it, and a secret as the whole of an expression.
///
/// Scenario: `pack`'s `order_id` reads the start's output; `secrets.floor`, whole; `secrets.floor`
/// joined to text; and the output of `sent`, which stands after `pack`.
///
/// Expected behavior:
/// - the first two are taken;
/// - the third is refused at `order_id`, as a secret read elsewhere than as the whole of an
///   expression, and the fourth there too, since no path leads from `sent` to `pack`.
#[test]
fn the_configuration_of_a_mounted_process_s_node_reads_what_an_effect_s_may() {
    let at = "/nodes/1/with/order_id";
    let read = |expression: &str| found_with(at, expr(expression));
    assert_eq!(read("steps.start.output.order_id"), []);
    assert_eq!(read("secrets.floor"), []);
    assert_eq!(
        read("secrets.floor & \"x\""),
        [found(at, Rule::ReadNotAllowed, SECRET_ELSEWHERE)]
    );
    assert_eq!(
        read("steps.sent.output.order_id"),
        [found(at, Rule::NotAnAncestor, &no_path("sent"))]
    );
}

/// A template in the configuration of a mounted process's node is given by its form, as in an
/// effect's (manifest §2, document §4).
///
/// Scenario: `pack`'s `order_id`, which its kind's manifest says takes a template, holds
/// `Order {{ input.order_id }}`.
///
/// Expected behavior:
/// - the graph gives `order_id` as the template of the text and the slot's path.
#[test]
fn a_template_in_the_configuration_of_a_mounted_process_s_node_is_given_by_its_form() {
    let takes = "/config/properties/order_id/x-takes";
    let manifest = changed(pack(), takes, Some(json!("template")));
    let written = json!("Order {{ input.order_id }}");
    let document = changed(packing(), "/nodes/1/with/order_id", Some(written));
    let graph = checked_beside(&document, &projects::lock_file(&[manifest])).unwrap();
    let Some(Shape::Mounted(pack)) = graph.node(&Name("pack".to_owned())).map(Node::shape) else {
        panic!("`pack` is no mounted process's node");
    };
    assert_eq!(
        form(&pack.manifested().configuration()["order_id"]),
        json!({"template": ["Order ", {"slot": "input.order_id"}]})
    );
}
