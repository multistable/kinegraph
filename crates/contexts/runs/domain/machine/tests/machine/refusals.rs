// SPDX-License-Identifier: Apache-2.0
//! What a step does not apply: a start from a graph that holds what this build does not carry out, refused once and whole; an occurrence with no run; a state of another revision; and a start from a node that is no trigger.

use graphs::Name;
use kinegraph_machine::{ExpressionField, NotApplied, NotCarriedOut, apply};
use runs::{AttemptKey, Occurrence, Settled, Settlement, TimerKey};
use serde_json::{Value, json};

use crate::{document, emitted, graph, graph_beside, now, started, step};

/// Returns a node's id.
fn name(id: &str) -> Name {
    Name(id.to_owned())
}

/// Returns the document of a start and the nodes `nodes`, each after the start where `edges` leaves it out, with `edges` where they are given.
fn after_a_start(nodes: &[Value], edges: Option<Value>) -> Value {
    let mut all = vec![json!({"id": "start", "kind": "on_start@1"})];
    all.extend_from_slice(nodes);
    let edges = edges.unwrap_or_else(|| {
        Value::Array(
            nodes
                .iter()
                .map(|node| json!({"from": "start", "to": node["id"]}))
                .collect(),
        )
    });
    document(&Value::Array(all), &edges, None)
}

/// Returns what a start of the run of `document` is refused with, or none where it is applied.
fn refusal(document: &Value) -> Option<NotApplied> {
    step(&graph(document), None, &started("start", json!({}))).err()
}

/// One thing that this build does not carry out, in a document of its own: the nodes after the start, the edges, and what the start is refused with.
struct Thing {
    nodes: Vec<Value>,
    edges: Vec<Value>,
    refused: NotCarriedOut,
}

/// Returns a thing of nodes each after the start.
fn after_start(nodes: Vec<Value>, refused: NotCarriedOut) -> Thing {
    let edges = nodes
        .iter()
        .map(|node| json!({"from": "start", "to": node["id"]}))
        .collect();
    Thing {
        nodes,
        edges,
        refused,
    }
}

/// Returns each thing that this build does not carry out, in the order of the document that holds them all.
fn things() -> Vec<Thing> {
    let transform = |id: &str, with: Value| json!({"id": id, "kind": "transform@1", "with": with});
    let mut guarded = transform("g", json!({"value": true}));
    guarded["when"] = json!({"$expr": "true"});
    vec![
        after_start(
            vec![transform(
                "s",
                json!({"value": true, "value_schema": {"type": "boolean"}}),
            )],
            NotCarriedOut::ValueSchema { node: name("s") },
        ),
        after_start(vec![guarded], NotCarriedOut::Guard { node: name("g") }),
        Thing {
            nodes: vec![transform("t", json!({"value": true}))],
            edges: vec![json!({"from": "start", "to": "t", "when": {"$expr": "true"}})],
            refused: NotCarriedOut::EdgeGuard {
                from: name("start"),
                port: name("main"),
                to: name("t"),
            },
        },
        after_start(
            vec![
                json!({"id": "w", "kind": "wait@1", "with": {"duration_seconds": {"$expr": "input.s"}}}),
            ],
            NotCarriedOut::Expression {
                node: name("w"),
                field: ExpressionField::DurationSeconds,
            },
        ),
    ]
}

/// A start is refused where its graph holds what this build does not carry out, and the refusal names each such thing by its place, in the document's order.
///
/// Scenario: one document for each thing: a transform's `value_schema`, a node's guard, an edge's guard, and a wait whose `duration_seconds` is an expression; one document that holds all of them; and one transform `x` that holds three: a `value_schema`, its own guard, and an in-edge with a guard.
///
/// Expected behavior:
/// - each document of one thing is refused with that thing alone, named by its node and field, or its edge;
/// - the document of all of them is refused with each, in the order of its nodes, each node's own before the guards of the edges that enter it;
/// - `x` is refused with its three in that order: the `value_schema`, its guard, and its in-edge's guard.
#[test]
fn a_start_is_refused_with_each_thing_that_this_build_does_not_carry_out() {
    let (mut nodes, mut edges, mut refused) = (Vec::new(), Vec::new(), Vec::new());
    for thing in things() {
        let alone = after_a_start(&thing.nodes, Some(Value::from(thing.edges.clone())));
        assert_eq!(
            refusal(&alone),
            Some(NotApplied::NotCarriedOut(vec![thing.refused.clone()])),
            "{:?}",
            thing.refused
        );
        nodes.extend(thing.nodes);
        edges.extend(thing.edges);
        refused.push(thing.refused);
    }
    let all = after_a_start(&nodes, Some(Value::from(edges)));
    assert_eq!(refusal(&all), Some(NotApplied::NotCarriedOut(refused)));
    let x = json!({
        "id": "x",
        "kind": "transform@1",
        "when": {"$expr": "true"},
        "with": {"value": 1, "value_schema": {"type": "number"}}
    });
    let guarded = json!([{"from": "start", "to": "x", "when": {"$expr": "true"}}]);
    assert_eq!(
        refusal(&after_a_start(&[x], Some(guarded))),
        Some(NotApplied::NotCarriedOut(vec![
            NotCarriedOut::ValueSchema { node: name("x") },
            NotCarriedOut::Guard { node: name("x") },
            NotCarriedOut::EdgeGuard {
                from: name("start"),
                port: name("main"),
                to: name("x"),
            },
        ]))
    );
}

/// A start is refused where its graph holds a node of a mounted process one of whose ports does not close, before any state exists, with each expression of its configuration that reads what the node is given no value of.
///
/// Scenario: a run is started of a document of a start and `pack`, a node of the mounted process `shop.pack@1`, which closes on `packed` and emits on `box` and `aisle` as it goes, and whose `order_id` is a literal; of one whose `order_id` reads `secrets.k`; and of one whose `order_id` reads it and whose every port closes.
///
/// Expected behavior:
/// - the first start is refused with the mounted work of `pack`, once for each port that does not close, by their names, and says so in one sentence;
/// - the second with those and then the read, at `/nodes/1/with/order_id`;
/// - the third with the read alone.
#[test]
fn a_start_is_refused_with_the_mounted_work_of_a_port_that_does_not_close() {
    let stays = json!({"schema": {"type": "object"}});
    let mut pack = json!({
        "manifest": 1,
        "kind": "shop.pack",
        "version": "1",
        "shape": "process",
        "description": "Pack an order.",
        "config": {
            "type": "object",
            "properties": {"order_id": {"type": "string", "x-takes": "expression"}},
            "additionalProperties": false
        },
        "ports": {
            "packed": {"closes": true, "schema": {"type": "object"}},
            "box": stays,
            "aisle": stays
        },
        "runner": "temporal",
        "timeout_seconds": 60
    });
    let refused = |pack: &Value, order_id: Value| {
        let node = json!({"id": "pack", "kind": "shop.pack@1", "with": {"order_id": order_id}});
        let graph = graph_beside(&after_a_start(&[node], None), std::slice::from_ref(pack));
        step(&graph, None, &started("start", json!({}))).unwrap_err()
    };
    let [aisle, box_] = ["aisle", "box"].map(|port| NotCarriedOut::Mounted {
        node: name("pack"),
        port: name(port),
    });
    let alone = refused(&pack, json!("o1"));
    assert_eq!(
        alone,
        NotApplied::NotCarriedOut(vec![aisle.clone(), box_.clone()])
    );
    assert_eq!(
        alone.to_string(),
        "The run is not started, since its graph holds what this build does not carry out: \
         the mounted work of the node `pack`, whose port `aisle` does not close; \
         the mounted work of the node `pack`, whose port `box` does not close."
    );
    let read = NotCarriedOut::Source {
        position: "/nodes/1/with/order_id".parse().unwrap(),
        source: "secrets".to_owned(),
    };
    let secret = json!({"$expr": "secrets.k"});
    assert_eq!(
        refused(&pack, secret.clone()),
        NotApplied::NotCarriedOut(vec![aisle, box_, read.clone()])
    );
    pack["ports"]
        .as_object_mut()
        .unwrap()
        .retain(|port, _| port == "packed");
    assert_eq!(
        refused(&pack, secret),
        NotApplied::NotCarriedOut(vec![read])
    );
}

/// A start is refused where its graph holds a receive, whose messages this build does not take, before any state exists, with the node named (foundations §2.5).
///
/// Scenario: a run is started of a document of a start, a transform `s` after it, a receive `asked` named `nudge` and a transform `told` after it, which reads what the receive emitted; and of one whose `told` states a `value_schema` too.
///
/// Expected behavior:
/// - the first start is refused with the receive of `asked` alone, and says so in one sentence;
/// - the second with that receive and then the `value_schema` of `told`, in the document's order.
#[test]
fn a_start_is_refused_with_the_receive_of_a_node() {
    let refused = |told: Value| {
        let nodes = json!([
            {"id": "start", "kind": "on_start@1"},
            {"id": "s", "kind": "transform@1", "with": {"value": 1}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}},
            {"id": "told", "kind": "transform@1", "with": told}
        ]);
        let edges = json!([{"from": "start", "to": "s"}, {"from": "asked", "to": "told"}]);
        refusal(&document(&nodes, &edges, None)).unwrap()
    };
    let value = json!({"$expr": "steps.asked.output"});
    let receive = NotCarriedOut::Receive {
        node: name("asked"),
    };
    let alone = refused(json!({"value": value}));
    assert_eq!(alone, NotApplied::NotCarriedOut(vec![receive.clone()]));
    assert_eq!(
        alone.to_string(),
        "The run is not started, since its graph holds what this build does not carry out: \
         the receive of the node `asked`."
    );
    assert_eq!(
        refused(json!({"value": value, "value_schema": {"type": "object"}})),
        NotApplied::NotCarriedOut(vec![
            receive,
            NotCarriedOut::ValueSchema { node: name("told") }
        ])
    );
}

/// A refusal says the things that it names in one sentence: each after the colon in lower case, separated, and one full stop at the end.
///
/// Scenario: a document of a start, a transform `g` with a guard and a wait `w` whose `duration_seconds` is an expression is started.
///
/// Expected behavior:
/// - the refusal reads "The run is not started, since its graph holds what this build does not carry out: the guard of the node `g`; the expression in `duration_seconds` of the node `w`."
#[test]
fn a_refusal_names_each_thing_in_one_sentence() {
    let guarded = json!({"id": "g", "kind": "transform@1", "when": {"$expr": "true"}, "with": {"value": true}});
    let wait =
        json!({"id": "w", "kind": "wait@1", "with": {"duration_seconds": {"$expr": "input.s"}}});
    let said = refusal(&after_a_start(&[guarded, wait], None)).map(|refusal| refusal.to_string());
    assert_eq!(
        said.as_deref(),
        Some(
            "The run is not started, since its graph holds what this build does not carry out: \
             the guard of the node `g`; the expression in `duration_seconds` of the node `w`."
        )
    );
}

/// An occurrence that is not a start, with no run started, is not applied.
///
/// Scenario: a timer that fired, an attempt that settled and an emission are each applied with no state.
///
/// Expected behavior:
/// - each is refused as having no run.
#[test]
fn an_occurrence_with_no_run_is_refused() {
    let graph = graph(&after_a_start(&[], Some(json!([]))));
    let fired = Occurrence::TimerFired {
        key: TimerKey("[]".to_owned()),
    };
    let settled = Occurrence::AttemptSettled {
        key: AttemptKey("[]".to_owned()),
        settlement: Settled::Given(Settlement::Result(json!({}))),
    };
    for occurrence in [fired, settled, emitted("pack", "e-1", "packed", json!({}))] {
        assert_eq!(
            step(&graph, None, &occurrence).err(),
            Some(NotApplied::NoRun),
            "{occurrence:?}"
        );
    }
}

/// A state is applied only with the revision that its run started from.
///
/// Scenario: a run starts from a revision, and its `started` is applied again to its state with another revision's digest.
///
/// Expected behavior:
/// - it is refused as a state of another revision.
#[test]
fn a_state_of_another_revision_is_refused() {
    let graph = graph(&after_a_start(&[], Some(json!([]))));
    let state = step(&graph, None, &started("start", json!({})))
        .unwrap()
        .state;
    let other = format!("sha256:{}", "b".repeat(64)).parse().unwrap();
    let applied = apply(
        &graph,
        &other,
        Some(&state),
        &started("start", json!({})),
        now(),
    );
    assert_eq!(applied.err(), Some(NotApplied::OtherRevision));
}

/// A start that names a node that is not one of the graph's triggers is not applied.
///
/// Scenario: a document of a start and a transform `t` is started from `t`, and from `nowhere`, which it does not hold.
///
/// Expected behavior:
/// - each is refused, naming the node that the start names.
#[test]
fn a_start_from_a_node_that_is_no_trigger_is_refused() {
    let graph = graph(&after_a_start(
        &[json!({"id": "t", "kind": "transform@1", "with": {"value": 1}})],
        None,
    ));
    for node in ["t", "nowhere"] {
        assert_eq!(
            step(&graph, None, &started(node, json!({}))).err(),
            Some(NotApplied::NotATrigger { node: name(node) })
        );
    }
}
