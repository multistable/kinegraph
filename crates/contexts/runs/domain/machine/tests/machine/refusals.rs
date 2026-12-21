// SPDX-License-Identifier: Apache-2.0
//! What a step does not apply: a start from a graph that holds what this build does not carry out, refused once and whole; an occurrence with no run; a state of another revision; and a start from a node that is no trigger.

use graphs::{KindName, KindVersion, Name};
use kinegraph_machine::{NotApplied, NotCarriedOut, Revision, apply};
use runs::{AttemptKey, Occurrence, Settlement, TimerKey};
use serde_json::{Value, json};

use crate::{graph, now, started, step};

/// Returns a node's id.
fn name(id: &str) -> Name {
    Name(id.to_owned())
}

/// Returns the refusal of the node `id`, of version 1 of the core kind `kind`, which this build does not fire.
fn of_kind(id: &str, kind: &str) -> NotCarriedOut {
    NotCarriedOut::Kind {
        node: name(id),
        kind: KindName(kind.to_owned()),
        version: KindVersion("1".to_owned()),
    }
}

/// Returns a document of a start and the nodes `nodes`, each after the start where `edges` leaves it out, with `edges` and `output` where they are given.
fn document(nodes: &[Value], edges: Option<Value>, output: Option<Value>) -> Value {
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
    let mut document = json!({"kinegraph": 1, "name": "refused", "nodes": all, "edges": edges});
    if let Some(output) = output {
        document["output"] = output;
    }
    document
}

/// Returns what a start of the run of `document` is refused with, or none where it is applied.
fn refusal(document: &Value) -> Option<NotApplied> {
    step(&graph(document), None, &started("start", json!({}))).err()
}

/// One thing that this build does not carry out, in a document of its own: the nodes after the start, the edges, the output where there is one, and what the start is refused with.
struct Thing {
    nodes: Vec<Value>,
    edges: Vec<Value>,
    output: Option<Value>,
    refused: NotCarriedOut,
}

/// Returns a thing of nodes each after the start, with no output.
fn after_start(nodes: Vec<Value>, refused: NotCarriedOut) -> Thing {
    let edges = nodes
        .iter()
        .map(|node| json!({"from": "start", "to": node["id"]}))
        .collect();
    Thing {
        nodes,
        edges,
        output: None,
        refused,
    }
}

/// Returns each thing that this build does not carry out, in the order of the document that holds them all.
fn things() -> Vec<Thing> {
    let transform = |id: &str, with: Value| json!({"id": id, "kind": "transform@1", "with": with});
    let expressed = |id: &str| NotCarriedOut::Expression {
        node: name(id),
        field: "value".to_owned(),
    };
    let mut guarded = transform("g", json!({"value": true}));
    guarded["when"] = json!({"$expr": "true"});
    vec![
        after_start(
            vec![transform("e", json!({"value": {"$expr": "input.a"}}))],
            expressed("e"),
        ),
        after_start(
            vec![transform(
                "n",
                json!({"value": [true, {"k": {"$expr": "input.a"}}]}),
            )],
            expressed("n"),
        ),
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
            output: None,
            refused: NotCarriedOut::EdgeGuard {
                from: name("start"),
                port: name("main"),
                to: name("t"),
            },
        },
        Thing {
            nodes: vec![
                json!({"id": "c", "kind": "switch@1", "with": {"cases": [{"port": "yes", "when": {"$expr": "true"}}], "default_port": "no"}}),
                json!({"id": "y", "kind": "transform@1", "join": "any_success", "with": {"value": true}}),
            ],
            edges: vec![
                json!({"from": "start", "to": "c"}),
                json!({"from": "c", "port": "yes", "to": "y"}),
                json!({"from": "c", "port": "no", "to": "y"}),
            ],
            output: None,
            refused: of_kind("c", "switch"),
        },
        after_start(
            vec![json!({"id": "w", "kind": "wait@1", "with": {"duration_seconds": 60}})],
            of_kind("w", "wait"),
        ),
        Thing {
            nodes: vec![],
            edges: vec![],
            output: Some(json!({"o": [{"$expr": "input.a"}]})),
            refused: NotCarriedOut::Output,
        },
    ]
}

/// A start is refused where its graph holds what this build does not carry out, and the refusal names each such thing by its place, in the document's order.
///
/// Scenario: one document for each thing: a transform's value that is an expression, one that holds an expression in a list, a transform's `value_schema`, a node's guard, an edge's guard, a switch, a wait, and an output that holds an expression in a list; and one document that holds all of them.
///
/// Expected behavior:
/// - each document of one thing is refused with that thing alone, named by its node and field, its edge, its node and kind, or the output;
/// - the document of all of them is refused with each, in the order of its nodes, each node's own before the guards of the edges that enter it, and the output last.
#[test]
fn a_start_is_refused_with_each_thing_that_this_build_does_not_carry_out() {
    let (mut nodes, mut edges, mut output, mut refused) =
        (Vec::new(), Vec::new(), None, Vec::new());
    for thing in things() {
        let alone = document(
            &thing.nodes,
            Some(Value::from(thing.edges.clone())),
            thing.output.clone(),
        );
        assert_eq!(
            refusal(&alone),
            Some(NotApplied::NotCarriedOut(vec![thing.refused.clone()])),
            "{:?}",
            thing.refused
        );
        nodes.extend(thing.nodes);
        edges.extend(thing.edges);
        output = output.or(thing.output);
        refused.push(thing.refused);
    }
    let all = document(&nodes, Some(Value::from(edges)), output);
    assert_eq!(refusal(&all), Some(NotApplied::NotCarriedOut(refused)));
}

/// A refusal says the things that it names in one sentence: each after the colon in lower case, separated, and one full stop at the end.
///
/// Scenario: a document of a start, a transform `g` with a guard and a wait `w` is started.
///
/// Expected behavior:
/// - the refusal reads "The run is not started, since its graph holds what this build does not carry out: the guard of the node `g`; the node `w`, of the kind `wait@1`."
#[test]
fn a_refusal_names_each_thing_in_one_sentence() {
    let guarded = json!({"id": "g", "kind": "transform@1", "when": {"$expr": "true"}, "with": {"value": true}});
    let wait = json!({"id": "w", "kind": "wait@1", "with": {"duration_seconds": 60}});
    let said = refusal(&document(&[guarded, wait], None, None)).map(|refusal| refusal.to_string());
    assert_eq!(
        said.as_deref(),
        Some(
            "The run is not started, since its graph holds what this build does not carry out: \
             the guard of the node `g`; the node `w`, of the kind `wait@1`."
        )
    );
}

/// An occurrence that is not a start, with no run started, is not applied.
///
/// Scenario: a timer that fired and an attempt that settled are each applied with no state.
///
/// Expected behavior:
/// - each is refused as having no run.
#[test]
fn an_occurrence_with_no_run_is_refused() {
    let graph = graph(&document(&[], Some(json!([])), None));
    let fired = Occurrence::TimerFired {
        key: TimerKey("[]".to_owned()),
    };
    let settled = Occurrence::AttemptSettled {
        key: AttemptKey("[]".to_owned()),
        settlement: Settlement::Result(json!({})),
    };
    for occurrence in [fired, settled] {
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
    let graph = graph(&document(&[], Some(json!([])), None));
    let state = step(&graph, None, &started("start", json!({})))
        .unwrap()
        .state;
    let other = format!("sha256:{}", "b".repeat(64)).parse().unwrap();
    let applied = apply(
        Revision {
            graph: &graph,
            digest: &other,
        },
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
    let graph = graph(&document(
        &[json!({"id": "t", "kind": "transform@1", "with": {"value": 1}})],
        None,
        None,
    ));
    for node in ["t", "nowhere"] {
        assert_eq!(
            step(&graph, None, &started(node, json!({}))).err(),
            Some(NotApplied::NotATrigger { node: name(node) })
        );
    }
}
