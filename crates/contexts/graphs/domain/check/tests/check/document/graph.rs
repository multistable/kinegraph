// SPDX-License-Identifier: Apache-2.0
//! What a graph shows of the document that the check took: its nodes in order, each with its
//! shape and its ports, its edges by the nodes and ports that they join, each node's join and
//! what its failure does as they hold, each guard and each value that may be an expression by
//! its form, and a schema as the document writes it, with the validator that the check read it
//! with; and that a document with a finding gives no graph.

use graphs::{Join, Name, OnError, Rule};
use kinegraph_check::{Graph, Node, Shape, Trigger};
use serde_json::{Value, json};
use validator::Unmet;

use crate::document::{changed, checked, document, form, found, guarded, judges_as};

/// Returns the name of a node or a port.
fn name(name: &str) -> Name {
    Name(name.to_owned())
}

/// Returns the ids of `nodes`.
fn ids<'n>(nodes: impl Iterator<Item = &'n Node>) -> Vec<&'n str> {
    nodes.map(|node| node.id().0.as_str()).collect()
}

/// A document of a trigger, transforms, a choice and a wait is a graph, whose nodes stand in the
/// document's order, each with its kind, its version and its shape.
///
/// Scenario: the document of a start, a transform, a switch, a wait and a transform that two
/// edges enter is checked.
///
/// Expected behavior:
/// - it is a graph, of the document's name, of an input judged as its `input_schema` judges
///   it, and of its `output` by its form: an object whose one member is an expression;
/// - its nodes are `start`, `amount`, `route`, `hold` and `done`, in that order, and `route` is
///   found by its id, of the kind `switch` at version `1`; no node is found by an id that the
///   document does not hold;
/// - the shapes are a trigger, a transform, a choice, a wait and a transform, and `start` is
///   the one trigger.
#[test]
fn a_document_of_the_four_kinds_is_a_graph_of_its_nodes_in_order() {
    let graph = checked(&document()).unwrap();
    assert_eq!(graph.name().as_str(), "refunds");
    let input = graph.input_validator().unwrap();
    judges_as(
        input,
        "",
        &json!({"type": "object"}),
        &[json!({}), json!(1)],
    );
    let output = json!({"object": [["done", {"expression": "steps.done.output.value"}]]});
    assert_eq!(graph.output().map(form), Some(output));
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
    let shapes: Vec<&str> = graph
        .nodes()
        .iter()
        .map(|node| match node.shape() {
            Shape::Trigger(_) => "trigger",
            Shape::Transform(_) => "transform",
            Shape::Choice(_) => "choice",
            Shape::Wait(_) => "wait",
            Shape::Effect(_) => "effect",
            Shape::Mounted(_) => "mounted",
            Shape::Receive(_) => "receive",
        })
        .collect();
    let expected = ["trigger", "transform", "choice", "wait", "transform"];
    assert_eq!(shapes, expected);
    assert_eq!(ids(graph.triggers()), ["start"]);
}

/// A node's ports are a choice's cases' in their order and then its default, each once, and
/// `main` of any other node of the document; and then `error`, of every one that settles once.
///
/// Scenario: the switch of the document is given a second case, `small`, which its default
/// names too, and a third, `medium`, whose edge enters the wait, which names its join.
///
/// Expected behavior:
/// - the switch's ports are `large`, `small`, `medium` and `error`;
/// - the start's, the transform's and the wait's are `main` and `error`.
#[test]
fn a_choice_s_ports_are_its_cases_and_its_default_each_once() {
    let cases = json!([
        {"port": "large", "when": {"$expr": "true"}},
        {"port": "small", "when": {"$expr": "true"}},
        {"port": "medium", "when": {"$expr": "true"}}
    ]);
    let medium = json!({"from": "route", "port": "medium", "to": "hold"});
    let document = changed(document(), "/nodes/2/with/cases", Some(cases));
    let document = changed(document, "/nodes/3/join", Some(json!("any_success")));
    let graph = checked(&changed(document, "/edges/5", Some(medium))).unwrap();
    let ports = |id: &str| graph.node(&name(id)).unwrap().ports().to_vec();
    assert_eq!(
        ports("route"),
        [name("large"), name("small"), name("medium"), name("error")]
    );
    for id in ["start", "amount", "hold"] {
        assert_eq!(ports(id), [name("main"), name("error")]);
    }
}

/// A node gives its join and what its failure does as they hold: as the document states them,
/// or as document §2 has them where it leaves them out. It gives its own guard by its form, and
/// none where it writes none.
///
/// Scenario: the last transform states `any_success`, and is given a guard, a predicate, and
/// `on_error: continue`; the start states none of the three.
///
/// Expected behavior:
/// - the transform's join is `any_success`, its guard a predicate of the subject
///   `input.cents`, and its failure continues;
/// - the start's join is `Join::LEFT_OUT` and its failure `OnError::LEFT_OUT`, the format's names
///   for a node that leaves them out; it has no guard.
#[test]
fn a_node_gives_its_join_and_failure_as_they_hold_and_its_guard_by_its_form() {
    let guard = json!({"op": "is_truthy", "subject": "input.cents"});
    let document = changed(document(), "/nodes/4/when", Some(guard.clone()));
    let document = changed(document, "/nodes/4/on_error", Some(json!("continue")));
    let graph = checked(&document).unwrap();
    let done = graph.node(&name("done")).unwrap();
    assert_eq!(done.join(), Join::AnySuccess);
    let predicate = json!({"predicate": ["input.cents"]});
    assert_eq!(done.when().map(guarded), Some(predicate));
    assert_eq!(done.on_error(), OnError::Continue);
    let start = graph.node(&name("start")).unwrap();
    let held = (start.join(), start.when(), start.on_error());
    assert_eq!(held, (Join::LEFT_OUT, None, OnError::LEFT_OUT));
}

/// Each join and each `on_error` that a node states is given as the one of that name: the
/// format writes what the node gives as the name that the document wrote.
///
/// Scenario: the last transform states each of the six joins in turn, and the first transform
/// each of the two `on_error`s.
///
/// Expected behavior:
/// - for each, the format writes the node's join, or what its failure does, as the name stated.
#[test]
fn each_join_and_each_on_error_is_given_as_the_one_of_its_name() {
    for written in Join::ALL.map(Join::word) {
        let document = changed(document(), "/nodes/4/join", Some(json!(written)));
        let graph = checked(&document).unwrap();
        let join = graph.node(&name("done")).unwrap().join();
        assert_eq!(serde_json::to_value(join).unwrap(), Value::from(written));
    }
    for written in OnError::ALL.map(OnError::word) {
        let document = changed(document(), "/nodes/1/on_error", Some(json!(written)));
        let graph = checked(&document).unwrap();
        let on_error = graph.node(&name("amount")).unwrap().on_error();
        assert_eq!(
            serde_json::to_value(on_error).unwrap(),
            Value::from(written)
        );
    }
}

/// A whole number that the document writes leaves the graph as one, with no fraction.
///
/// Scenario: the last transform's value is `{"seconds": 86400}`, and the value that the graph
/// gives, written as the document writes it, is written by `serde_json`.
///
/// Expected behavior:
/// - it is written `{"seconds":86400}`, and not `86400.0`.
#[test]
fn a_whole_number_leaves_the_graph_whole() {
    let value = json!({"seconds": 86400});
    let graph = checked(&changed(document(), "/nodes/4/with/value", Some(value))).unwrap();
    let Shape::Transform(done) = graph.node(&name("done")).unwrap().shape() else {
        panic!("done is no transform");
    };
    let written = serde_json::to_string(&done.value().written()).unwrap();
    assert_eq!(written, r#"{"seconds":86400}"#);
}

/// A document with a finding gives no graph, though every field that a graph is made of was
/// read.
///
/// Scenario: a second edge from the wait enters the last transform, so that two edges share
/// their `from`, `port` and `to`.
///
/// Expected behavior:
/// - no graph, and the one finding, at the second edge.
#[test]
fn a_document_with_a_finding_gives_no_graph_though_every_field_was_read() {
    let again = json!({"from": "hold", "to": "done"});
    let message = "Another edge leaves the port \"main\" of \"hold\" for \"done\", and no two \
                   edges share all three.";
    let checked = checked(&changed(document(), "/edges/5", Some(again)));
    assert_eq!(
        checked.map(|_| ()),
        Err(vec![found("/edges/5", Rule::StatedTwice, message)])
    );
}

/// A node's in-edges, and its out-edges by port, come in the document's order, each with the
/// port that it leaves, `main` where the document leaves it out, and its guard by its form.
///
/// Scenario: the edge from the wait to the last transform is given a guard, and a second edge
/// from the switch's `small` port enters the wait, which names its join.
///
/// Expected behavior:
/// - the last transform's in-edges leave `route` by `small` and `hold` by `main`, the second
///   with its guard, an expression;
/// - the switch's out-edges on `small` enter `done` and then `hold`, and on `large` enter
///   `hold`; a port that it does not have has none.
#[test]
fn a_node_s_edges_come_in_the_document_s_order_with_their_guards() {
    let guard = json!({"$expr": "steps.hold.successful"});
    let document = changed(document(), "/edges/4/when", Some(guard.clone()));
    let document = changed(document, "/nodes/3/join", Some(json!("any_success")));
    let small = json!({"from": "route", "port": "small", "to": "hold"});
    let graph = checked(&changed(document, "/edges/5", Some(small))).unwrap();
    let entering: Vec<_> = graph
        .in_edges(&name("done"))
        .map(|edge| {
            let when = edge.when().map(guarded);
            (edge.from().0.as_str(), edge.port().0.as_str(), when)
        })
        .collect();
    let when = Some(json!({"expression": "steps.hold.successful"}));
    assert_eq!(entering, [("route", "small", None), ("hold", "main", when)]);
    let leaving = |port: &str| -> Vec<String> {
        let edges = graph.out_edges(&name("route"), &name(port));
        edges.map(|edge| edge.to().0.clone()).collect()
    };
    assert_eq!(leaving("small"), ["done", "hold"]);
    assert_eq!(leaving("large"), ["hold"]);
    assert_eq!(leaving("main"), Vec::<String>::new());
}

/// A node may read each node from which a path of edges leads to it, each with the ports of
/// which an edge enters it or another such node; a node that no edge enters, and an id that
/// names no node, read none.
///
/// Scenario: the wait says `on_error: continue`, and an edge from its port `error` enters the
/// last transform; what the last transform, the wait, the start and `refund` may read is asked.
///
/// Expected behavior:
/// - the last transform may read `amount` by `main`, `hold` by `error` and `main`, `route` by
///   `large` and `small`, and `start` by `main`;
/// - the wait may read `amount` and `start` by `main`, and `route` by `large` alone, since
///   `small` enters the last transform, which is after the wait;
/// - the start and `refund` may read none.
#[test]
fn a_node_may_read_each_node_before_it_by_the_ports_that_lead_to_it() {
    let document = changed(document(), "/nodes/3/on_error", Some(json!("continue")));
    let failed = json!({"from": "hold", "port": "error", "to": "done"});
    let graph = checked(&changed(document, "/edges/5", Some(failed))).unwrap();
    let readable = |reader: &str| -> Vec<(&str, Vec<&str>)> {
        (graph.readable(&name(reader)).into_iter())
            .map(|(node, ports)| {
                let ports = ports.into_iter().map(|port| port.0.as_str()).collect();
                (node.0.as_str(), ports)
            })
            .collect()
    };
    let done = [
        ("amount", vec!["main"]),
        ("hold", vec!["error", "main"]),
        ("route", vec!["large", "small"]),
        ("start", vec!["main"]),
    ];
    assert_eq!(readable("done"), done);
    let hold = [
        ("amount", vec!["main"]),
        ("route", vec!["large"]),
        ("start", vec!["main"]),
    ];
    assert_eq!(readable("hold"), hold);
    assert_eq!(readable("start"), Vec::<(&str, Vec<&str>)>::new());
    assert_eq!(readable("refund"), readable("start"));
}

/// Returns the trigger `start` of `graph`.
fn start(graph: &Graph) -> &Trigger {
    let Some(Shape::Trigger(start)) = graph.node(&name("start")).map(Node::shape) else {
        panic!("start is no trigger");
    };
    start
}

/// Returns where in its schema each keyword stands that a value does not meet, of `unmet`.
fn keywords(unmet: Vec<Unmet>) -> Vec<String> {
    (unmet.into_iter())
        .map(|unmet| unmet.keyword_at.as_str().to_owned())
        .collect()
}

/// A graph gives the validator that the check read its `input_schema` with, once, and its start
/// that of its `event_schema`, each where the document writes it; two starts whose event schemas
/// are written apart are not equal.
///
/// Scenario: the document's `input_schema` requires `cents`, and the start's `event_schema`
/// requires `order_id`; then the document writes neither; then the start's `event_schema` is
/// `{}`.
///
/// Expected behavior:
/// - the input's validator refuses `{}`, by `required`, and takes `{"cents": 1}`; the event's
///   refuses `{}`, by `required`, and takes `{"order_id": "o1"}`;
/// - then neither is given;
/// - the start of `{}` is not the start that requires `order_id`.
#[test]
fn a_graph_gives_the_validators_of_its_input_s_and_its_event_s_schemas() {
    let required = |key: &str| json!({"type": "object", "required": [key]});
    let input = changed(document(), "/input_schema", Some(required("cents")));
    let event = json!({"event_schema": required("order_id")});
    let graph = checked(&changed(input, "/nodes/0/with", Some(event))).unwrap();
    let input = graph.input_validator().unwrap();
    assert_eq!(keywords(input.unmet(&json!({}))), ["/required"]);
    assert_eq!(keywords(input.unmet(&json!({"cents": 1}))), [""; 0]);
    let event = start(&graph).event_validator().unwrap();
    assert_eq!(keywords(event.unmet(&json!({}))), ["/required"]);
    assert_eq!(keywords(event.unmet(&json!({"order_id": "o1"}))), [""; 0]);
    let neither = checked(&changed(document(), "/input_schema", None)).unwrap();
    assert!(neither.input_validator().is_none());
    assert!(start(&neither).event_validator().is_none());
    let any = changed(
        document(),
        "/nodes/0/with",
        Some(json!({"event_schema": {}})),
    );
    assert_ne!(start(&checked(&any).unwrap()), start(&graph));
}
