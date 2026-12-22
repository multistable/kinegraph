// SPDX-License-Identifier: Apache-2.0
//! What a step does not apply: a start from a graph that holds what this build does not carry out, refused once and whole; an occurrence with no run; a state of another revision; and a start from a node that is no trigger.

use graphs::Name;
use kinegraph_machine::{ExpressionField, NotApplied, NotCarriedOut, apply};
use runs::{AttemptKey, Occurrence, Settlement, TimerKey};
use serde_json::{Value, json};

use crate::{document, graph, now, started, step};

/// Returns a node's id.
fn name(id: &str) -> Name {
    Name(id.to_owned())
}

/// Returns the document of a start and the nodes `nodes`, each after the start where `edges` leaves it out, with `edges` and `output` where they are given.
fn after_a_start(nodes: &[Value], edges: Option<Value>, output: Option<Value>) -> Value {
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
    document(&Value::Array(all), &edges, output)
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
/// Scenario: one document for each thing: a transform's `value_schema`, a node's guard, an edge's guard, a wait whose `duration_seconds` is an expression, and an output that reads `now` in a list; one document that holds all of them; and one transform `x` that holds four: an expression in `value` that reads `secrets`, a `value_schema`, its own guard, and an in-edge with a guard.
///
/// Expected behavior:
/// - each document of one thing is refused with that thing alone, named by its node and field, its edge, or the position of an expression and what it reads;
/// - the document of all of them is refused with each, in the order of its nodes, each node's own before the guards of the edges that enter it, and the output last;
/// - `x` is refused with its four in that order: the expression in `value`, the `value_schema`, its guard, and its in-edge's guard.
#[test]
fn a_start_is_refused_with_each_thing_that_this_build_does_not_carry_out() {
    let (mut nodes, mut edges, mut output, mut refused) =
        (Vec::new(), Vec::new(), None, Vec::new());
    for thing in things() {
        let alone = after_a_start(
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
    let all = after_a_start(&nodes, Some(Value::from(edges)), output);
    assert_eq!(refusal(&all), Some(NotApplied::NotCarriedOut(refused)));
    let x = json!({
        "id": "x",
        "kind": "transform@1",
        "when": {"$expr": "true"},
        "with": {"value": {"$expr": "secrets.k"}, "value_schema": {"type": "number"}}
    });
    let guarded = json!([{"from": "start", "to": "x", "when": {"$expr": "true"}}]);
    assert_eq!(
        refusal(&after_a_start(&[x], Some(guarded), None)),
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

/// Returns the value of `b` in `an_expression_is_refused_where_it_reads_what_is_not_given`: a list of expressions, each in its place.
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
        .chain(given.iter().map(expression))
        .collect()
}

/// A start is refused where an expression that it would work out reads what its reader is given no value of: each named by its position, in the order of the walk over the value's form, an object's members by their keys and a list's items in their order, so that no read named by its keys is taken for nothing (document §4, §6, types §2.2).
///
/// Scenario: a start, a literal transform `a` after it, a transform `b` after `a` and a transform `later` after `b`. `b`'s value is a list of expressions that read `secrets`, `event`, a key that names no source, `later`, which is after it, `b` itself, a field that `a`'s source does not have, a field that the run does not have and a node that the graph does not hold; of three that read what `b` is given: `input`, the whole of its sources, and `a`'s value; and of four that write an index between their keys: `steps.a[0].outputs`, `$[0].secrets`, `steps[0].later` and `run[0].deep`. The output reads `now`, the run's id, the space and `later`.
///
/// Expected behavior:
/// - the start is refused with the eight reads, named by their positions under `/nodes/2/with/value` and by what each names up to what is not given; the four reads with an index, each named by its keys, the index passed over; and the output's three reads of what it may not read, under `/output`;
/// - the refusal of a read says so, in its sentence.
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
    let at = |index: usize| format!("/nodes/2/with/value/{index}");
    let refused = refusal(&after_a_start(&nodes, Some(edges), Some(output)));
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
            source(&at(11), "steps.a.outputs"),
            source(&at(12), "secrets"),
            source(&at(13), "steps.later"),
            source(&at(14), "run.deep"),
            source("/output/now", "now"),
            source("/output/run", "run"),
            source("/output/space", "space"),
        ]))
    );
    let NotApplied::NotCarriedOut(things) = refused.unwrap() else {
        panic!("not carried out");
    };
    assert_eq!(
        NotApplied::NotCarriedOut(vec![things[0].clone(), things[1].clone()]).to_string(),
        "The run is not started, since its graph holds what this build does not carry out: \
         the expression at `/nodes/2/with/value/0`, which reads `secrets`; \
         the expression at `/nodes/2/with/value/1`, which reads `event`."
    );
}

/// A start is refused where its trigger's `input_mapping` reads a source other than `event`, the one source that a mapping is given (document §5, §7 item 14): named at the mapping's position, or at that of the expression in it, as an effect's configuration is.
///
/// Scenario: a trigger whose `input_mapping` is the expression `input.n`; one whose mapping is an object that reads, each under its own key and written out of their keys' order, `steps`, `space`, `secrets`, `run`, `now` and `input`, each source that a node's expression or the output may read and `secrets`, beside an `order` that reads `event.id`; and one whose mapping is `event.id` alone; each with a transform `t` after it, its start applied.
///
/// Expected behavior:
/// - the first is refused at `/nodes/0/with/input_mapping`, which reads `input`;
/// - the second with the six reads, by their keys, each at `/nodes/0/with/input_mapping/<key>` and naming its source, and nothing of `order`;
/// - the third is applied.
#[test]
fn a_trigger_s_mapping_is_refused_where_it_reads_a_source_other_than_event() {
    let starting = |mapping: Value| {
        document(
            &json!([
                {"id": "start", "kind": "on_start@1", "with": {"input_mapping": mapping}},
                {"id": "t", "kind": "transform@1", "with": {"value": 1}}
            ]),
            &json!([{"from": "start", "to": "t"}]),
            None,
        )
    };
    let source = |position: &str, source: &str| NotCarriedOut::Source {
        position: position.parse().unwrap(),
        source: source.to_owned(),
    };
    let whole = starting(json!({"$expr": "input.n"}));
    assert_eq!(
        refusal(&whole),
        Some(NotApplied::NotCarriedOut(vec![source(
            "/nodes/0/with/input_mapping",
            "input"
        )]))
    );
    let object = starting(json!({
        "steps": {"$expr": "steps.t.output"},
        "space": {"$expr": "space"},
        "secrets": {"$expr": "secrets.key"},
        "run": {"$expr": "run.id"},
        "order": {"$expr": "event.id"},
        "now": {"$expr": "now"},
        "input": {"$expr": "input.n"}
    }));
    let sources = ["input", "now", "run", "secrets", "space", "steps"];
    assert_eq!(
        refusal(&object),
        Some(NotApplied::NotCarriedOut(
            (sources.iter())
                .map(|key| source(&format!("/nodes/0/with/input_mapping/{key}"), key))
                .collect()
        ))
    );
    assert_eq!(refusal(&starting(json!({"$expr": "event.id"}))), None);
}

/// A start is refused where a switch's guard reads what its node is given no value of, by an expression's read or a predicate's subject, named at the guard's position by the first such read, in the order of the cases.
///
/// Scenario: a start and a switch `c` after it, with a transform after each of its ports, whose four cases read: `input`, which it is given, by an expression; `secrets` by an expression; `steps.ghost.output`, a node that the graph does not hold, by a predicate's subject; and `run.deep`, a field that the run does not have, by the second subject of an `and`.
///
/// Expected behavior:
/// - the start is refused with the last three, at `/nodes/1/with/cases/<case>/when`, each naming what it reads up to what is not given.
#[test]
fn a_switch_s_guard_is_refused_where_it_reads_what_is_not_given() {
    let cases = json!([
        {"port": "a", "when": {"$expr": "input.n > 1"}},
        {"port": "b", "when": {"$expr": "secrets.k = 1"}},
        {"port": "c", "when": {"op": "exists", "subject": "steps.ghost.output"}},
        {"port": "d", "when": {"op": "and", "conditions": [
            {"op": "exists", "subject": "input.n"},
            {"op": "exists", "subject": "run.deep"}
        ]}}
    ]);
    let mut nodes = vec![json!({"id": "c", "kind": "switch@1", "with": {"cases": cases}})];
    let mut edges = vec![json!({"from": "start", "to": "c"})];
    for port in ["a", "b", "c", "d"] {
        nodes.push(
            json!({"id": format!("after_{port}"), "kind": "transform@1", "with": {"value": 1}}),
        );
        edges.push(json!({"from": "c", "port": port, "to": format!("after_{port}")}));
    }
    let source = |case: usize, source: &str| NotCarriedOut::Source {
        position: format!("/nodes/1/with/cases/{case}/when").parse().unwrap(),
        source: source.to_owned(),
    };
    assert_eq!(
        refusal(&after_a_start(&nodes, Some(Value::from(edges)), None)),
        Some(NotApplied::NotCarriedOut(vec![
            source(1, "secrets"),
            source(2, "steps.ghost"),
            source(3, "run.deep"),
        ]))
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
    let said =
        refusal(&after_a_start(&[guarded, wait], None, None)).map(|refusal| refusal.to_string());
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
    let graph = graph(&after_a_start(&[], Some(json!([])), None));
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
    let graph = graph(&after_a_start(&[], Some(json!([])), None));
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
        None,
    ));
    for node in ["t", "nowhere"] {
        assert_eq!(
            step(&graph, None, &started(node, json!({}))).err(),
            Some(NotApplied::NotATrigger { node: name(node) })
        );
    }
}
