// SPDX-License-Identifier: Apache-2.0
//! What a graph shows of the document that the check took: its nodes in order, each with its
//! shape and its ports, its edges by the nodes and ports that they join, and what the document
//! writes as it writes it.

use graphs::{Join, Name, OnError};
use kinegraph_check::{Node, Shape};
use serde_json::json;

use crate::document::{changed, checked, document};

/// Returns the name of a node or a port.
fn name(name: &str) -> Name {
    Name(name.to_owned())
}

/// Returns the ids of `nodes`.
fn ids<'n>(nodes: impl Iterator<Item = &'n Node>) -> Vec<&'n str> {
    nodes.map(|node| node.id().0.as_str()).collect()
}

/// A document of the four kinds that this build checks is a graph, whose nodes stand in the
/// document's order, each with its kind, its version and its shape.
///
/// Scenario: the document of a start, a transform, a switch, a wait and a transform that two
/// edges enter is checked.
///
/// Expected behavior:
/// - it is a graph, of the document's name, its `input_schema` and its `output`, as written;
/// - its nodes are `start`, `amount`, `route`, `hold` and `done`, in that order, and `route` is
///   found by its id, of the kind `switch` at version `1`; no node is found by an id that the
///   document does not hold;
/// - the shapes are a trigger, a transform, a choice, a wait and a transform, and `start` is
///   the one trigger.
#[test]
fn a_document_of_the_four_kinds_is_a_graph_of_its_nodes_in_order() {
    let graph = checked(&document()).unwrap();
    assert_eq!(graph.name().0, "refunds");
    assert_eq!(graph.input_schema(), json!({"type": "object"}).as_object());
    let output = json!({"done": {"$expr": "steps.done.output.value"}});
    assert_eq!(graph.output(), Some(&output));
    assert_eq!(
        ids(graph.nodes().iter()),
        ["start", "amount", "route", "hold", "done"]
    );
    let route = graph.node(&name("route")).unwrap();
    assert_eq!(
        (route.kind().0.as_str(), route.version().0.as_str()),
        ("switch", "1")
    );
    assert_eq!(graph.node(&name("refund")), None);
    let shapes: Vec<Shape> = graph.nodes().iter().map(Node::shape).collect();
    let expected = [
        Shape::Trigger,
        Shape::Transform,
        Shape::Choice,
        Shape::Wait,
        Shape::Transform,
    ];
    assert_eq!(shapes, expected);
    assert_eq!(ids(graph.triggers()), ["start"]);
}

/// A node's ports are a choice's cases' in their order and then its default, each once, and
/// `main` of any other node.
///
/// Scenario: the switch of the document is given a second case, `small`, which its default
/// names too, and a third, `medium`.
///
/// Expected behavior:
/// - the switch's ports are `large`, `small` and `medium`;
/// - the start's, the transform's and the wait's are `main`.
#[test]
fn a_choice_s_ports_are_its_cases_and_its_default_each_once() {
    let cases = json!([
        {"port": "large", "when": {"$expr": "true"}},
        {"port": "small", "when": {"$expr": "true"}},
        {"port": "medium", "when": {"$expr": "true"}}
    ]);
    let medium = json!({"from": "route", "port": "medium", "to": "hold"});
    let document = changed(document(), "/nodes/2/with/cases", Some(cases));
    let graph = checked(&changed(document, "/edges/5", Some(medium))).unwrap();
    let ports = |id: &str| graph.node(&name(id)).unwrap().ports().to_vec();
    assert_eq!(
        ports("route"),
        [name("large"), name("small"), name("medium")]
    );
    for id in ["start", "amount", "hold"] {
        assert_eq!(ports(id), [name("main")]);
    }
}

/// A node gives its join, its own guard, what its failure does and its configuration as the
/// document states them, and none of them where it leaves one out.
///
/// Scenario: the last transform states `any_success`, and is given a guard and `on_error:
/// continue`; the start states none of the four.
///
/// Expected behavior:
/// - the transform's join is `any_success`, its guard and its configuration are as written,
///   and its failure continues;
/// - the start has no join, no guard, no `on_error` and no configuration.
#[test]
fn a_node_gives_its_join_guard_failure_and_configuration_as_written() {
    let guard = json!({"op": "is_truthy", "subject": "input.cents"});
    let document = changed(document(), "/nodes/4/when", Some(guard.clone()));
    let document = changed(document, "/nodes/4/on_error", Some(json!("continue")));
    let graph = checked(&document).unwrap();
    let done = graph.node(&name("done")).unwrap();
    assert_eq!(done.join(), Some(Join::AnySuccess));
    assert_eq!(done.when(), Some(&guard));
    assert_eq!(done.on_error(), Some(OnError::Continue));
    assert_eq!(done.with(), json!({"value": true}).as_object());
    let start = graph.node(&name("start")).unwrap();
    let stated = (start.join(), start.when(), start.on_error(), start.with());
    assert_eq!(stated, (None, None, None, None));
}

/// A node's in-edges, and its out-edges by port, come in the document's order, each with the
/// port that it leaves, `main` where the document leaves it out, and its guard as written.
///
/// Scenario: the edge from the wait to the last transform is given a guard, and a second edge
/// from the switch's `small` port enters the wait.
///
/// Expected behavior:
/// - the last transform's in-edges leave `route` by `small` and `hold` by `main`, the second
///   with its guard;
/// - the switch's out-edges on `small` enter `done` and then `hold`, and on `large` enter
///   `hold`; a port that it does not have has none.
#[test]
fn a_node_s_edges_come_in_the_document_s_order_with_their_guards() {
    let guard = json!({"$expr": "steps.hold.successful"});
    let document = changed(document(), "/edges/4/when", Some(guard.clone()));
    let small = json!({"from": "route", "port": "small", "to": "hold"});
    let graph = checked(&changed(document, "/edges/5", Some(small))).unwrap();
    let entering: Vec<_> = graph
        .in_edges(&name("done"))
        .map(|edge| (edge.from().0.as_str(), edge.port().0.as_str(), edge.when()))
        .collect();
    assert_eq!(
        entering,
        [("route", "small", None), ("hold", "main", Some(&guard))]
    );
    let leaving = |port: &str| -> Vec<String> {
        let edges = graph.out_edges(&name("route"), &name(port));
        edges.map(|edge| edge.to().0.clone()).collect()
    };
    assert_eq!(leaving("small"), ["done", "hold"]);
    assert_eq!(leaving("large"), ["hold"]);
    assert_eq!(leaving("main"), Vec::<String>::new());
}
