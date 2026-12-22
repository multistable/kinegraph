// SPDX-License-Identifier: Apache-2.0
//! What a step does not apply: a start from a graph that holds what this build does not carry out, refused once and whole; an occurrence with no run; a state of another revision; and a start from a node that is no trigger.

use graphs::{KindAndVersion, Name};
use kinegraph_machine::{ExpressionField, NotApplied, NotCarriedOut, apply};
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
        kind: KindAndVersion(format!("{kind}@1")),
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
            vec![
                json!({"id": "w", "kind": "wait@1", "with": {"duration_seconds": {"$expr": "input.s"}}}),
            ],
            NotCarriedOut::Expression {
                node: name("w"),
                field: ExpressionField::DurationSeconds,
            },
        ),
        Thing {
            nodes: vec![],
            edges: vec![],
            output: Some(json!({"o": [{"$expr": "now"}]})),
            refused: NotCarriedOut::Source {
                position: "/output/o/0".parse().unwrap(),
                source: "now".to_owned(),
            },
        },
    ]
}

/// A start is refused where its graph holds what this build does not carry out, and the refusal names each such thing by its place, in the document's order.
///
/// Scenario: one document for each thing: a transform's `value_schema`, a node's guard, an edge's guard, a switch, a wait whose `duration_seconds` is an expression, and an output that reads `now` in a list; one document that holds all of them; and one transform `x` that holds four: an expression in `value` that reads `secrets`, a `value_schema`, its own guard, and an in-edge with a guard.
///
/// Expected behavior:
/// - each document of one thing is refused with that thing alone, named by its node and field, its edge, its node and kind, or the position of an expression and what it reads;
/// - the document of all of them is refused with each, in the order of its nodes, each node's own before the guards of the edges that enter it, and the output last;
/// - `x` is refused with its four in that order: the expression in `value`, the `value_schema`, its guard, and its in-edge's guard.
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
    let x = json!({
        "id": "x",
        "kind": "transform@1",
        "when": {"$expr": "true"},
        "with": {"value": {"$expr": "secrets.k"}, "value_schema": {"type": "number"}}
    });
    let guarded = json!([{"from": "start", "to": "x", "when": {"$expr": "true"}}]);
    assert_eq!(
        refusal(&document(&[x], Some(guarded), None)),
        Some(NotApplied::NotCarriedOut(vec![
            NotCarriedOut::Source {
                position: "/nodes/1/with/value".parse().unwrap(),
                source: "secrets".to_owned(),
            },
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

/// Returns the value of `b` in `an_expression_is_refused_where_it_reads_what_is_not_given`: a list of expressions, each in its place, of which the eleventh's `$expr` is no text and the twelfth has a second key.
fn reads_everywhere() -> Value {
    let reads = [
        "secrets.key",
        "event",
        "nothing.here",
        "steps.later.output",
        "steps.b.output",
        "steps.a.outputs",
        "run.deep",
        "steps.ghost.output",
        "&& x",
        "$now()",
    ];
    let given = [
        "input.cents",
        "$keys($)",
        "steps.a.output.value",
        "steps.a[0].outputs",
        "$[0].secrets",
        "steps[0].later",
        "run[0].deep",
    ];
    let expression = |text: &&str| json!({"$expr": text});
    (reads.iter().map(expression))
        .chain([
            json!({"$expr": 5}),
            json!({"$expr": "input", "lang": "cel"}),
        ])
        .chain(given.iter().map(expression))
        .collect()
}

/// A start is refused where an expression that it would work out reads what its reader is given no value of, or is not read: each named by its position, in the order in which the document writes them, so that no read named by its keys is taken for nothing (document §4, §6, types §2.2).
///
/// Scenario: a start, a literal transform `a` after it, a transform `b` after `a` and a transform `later` after `b`. `b`'s value is a list of expressions that read `secrets`, `event`, a key that names no source, `later`, which is after it, `b` itself, a field that `a`'s source does not have, a field that the run does not have and a node that the graph does not hold; of a text in which `JSONata` reads nothing, of one that names `$now`, of an object whose `$expr` is no text, and of one with a second key; of three that read what `b` is given: `input`, the whole of its sources, and `a`'s value; and of four that write an index between their keys: `steps.a[0].outputs`, `$[0].secrets`, `steps[0].later` and `run[0].deep`. The output reads `now`, the run's id, the space and `later`.
///
/// Expected behavior:
/// - the start is refused with the eight reads, named by their positions under `/nodes/2/with/value` and by what each names up to what is not given; the four texts that are not read, by their positions; the four reads with an index, each named by its keys, the index passed over; and the output's three reads of what it may not read, under `/output`;
/// - the refusal of a read and of a text that is not read say so, in its sentence.
#[test]
fn an_expression_is_refused_where_it_reads_what_is_not_given() {
    let value = reads_everywhere();
    let nodes = [
        json!({"id": "a", "kind": "transform@1", "with": {"value": 1}}),
        json!({"id": "b", "kind": "transform@1", "with": {"value": value}}),
        json!({"id": "later", "kind": "transform@1", "with": {"value": 1}}),
    ];
    let edges = json!([{"from": "start", "to": "a"}, {"from": "a", "to": "b"}, {"from": "b", "to": "later"}]);
    let output = json!({"now": {"$expr": "now"}, "run": {"$expr": "run.id"}, "space": {"$expr": "space"}, "later": {"$expr": "steps.later.output"}});
    let source = |position: &str, source: &str| NotCarriedOut::Source {
        position: position.parse().unwrap(),
        source: source.to_owned(),
    };
    let unread = |position: &str| NotCarriedOut::Unread {
        position: position.parse().unwrap(),
    };
    let at = |index: usize| format!("/nodes/2/with/value/{index}");
    let refused = refusal(&document(&nodes, Some(edges), Some(output)));
    assert_eq!(
        refused,
        Some(NotApplied::NotCarriedOut(vec![
            source(&at(0), "secrets"),
            source(&at(1), "event"),
            source(&at(2), "nothing"),
            source(&at(3), "steps.later"),
            source(&at(4), "steps.b"),
            source(&at(5), "steps.a.outputs"),
            source(&at(6), "run.deep"),
            source(&at(7), "steps.ghost"),
            unread(&at(8)),
            unread(&at(9)),
            unread(&at(10)),
            unread(&at(11)),
            source(&at(15), "steps.a.outputs"),
            source(&at(16), "secrets"),
            source(&at(17), "steps.later"),
            source(&at(18), "run.deep"),
            source("/output/now", "now"),
            source("/output/run", "run"),
            source("/output/space", "space"),
        ]))
    );
    let NotApplied::NotCarriedOut(things) = refused.unwrap() else {
        panic!("not carried out");
    };
    assert_eq!(
        NotApplied::NotCarriedOut(vec![things[0].clone(), things[8].clone()]).to_string(),
        "The run is not started, since its graph holds what this build does not carry out: \
         the expression at `/nodes/2/with/value/0`, which reads `secrets`; \
         the expression at `/nodes/2/with/value/8`, which is not read."
    );
}

/// A start from a graph that holds an effect is refused, naming the effect's node by its kind and version, as a choice and a wait are named.
///
/// Scenario: a document of a start and an effect `ping` of `shop.ping@1`, checked beside a lock file that holds the manifest of `shop.ping` at version `1`, is started.
///
/// Expected behavior:
/// - the start is refused with one thing: the node `ping`, of the kind `shop.ping` at version `1`;
/// - the refusal names it as the document writes it: "the node `ping`, of the kind `shop.ping@1`".
#[test]
fn a_start_from_a_graph_with_an_effect_is_refused_naming_its_kind() {
    let manifest = json!({
        "manifest": 1,
        "kind": "shop.ping",
        "version": "1",
        "shape": "effect",
        "description": "Do one thing.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}}
    });
    let lock = json!({"lock": 1, "kinds": [manifest]}).to_string();
    let lock_file = check::check_lock_file(&check::parse(&lock, None).unwrap()).unwrap();
    let ping = json!({"id": "ping", "kind": "shop.ping@1"});
    let text = document(&[ping], None, None).to_string();
    let graph = check::check(&check::parse(&text, None).unwrap(), &lock_file).unwrap();
    let refused = step(&graph, None, &started("start", json!({}))).err();
    assert_eq!(
        refused,
        Some(NotApplied::NotCarriedOut(vec![NotCarriedOut::Kind {
            node: name("ping"),
            kind: KindAndVersion("shop.ping@1".to_owned()),
        }]))
    );
    assert_eq!(
        refused.map(|refused| refused.to_string()).as_deref(),
        Some(
            "The run is not started, since its graph holds what this build does not carry out: \
             the node `ping`, of the kind `shop.ping@1`."
        )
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
    let said = refusal(&document(&[guarded, wait], None, None)).map(|refusal| refusal.to_string());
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
