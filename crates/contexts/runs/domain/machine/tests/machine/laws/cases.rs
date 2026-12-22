// SPDX-License-Identifier: Apache-2.0
//! The cases that the laws are checked over: generated documents of triggers, transforms whose values are literals or expressions, some of which fail as they run, and waits of literal durations, each checked into its graph, with the occurrences that start a run and then arrive for it, its waits' timers among them; and the steps that they make.

use std::num::NonZeroU32;
use std::time::Duration;

use check::Graph;
use graphs::Name;
use json_strategies::values;
use kinegraph_machine::{Step, root_tag, timer_key};
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use runs::{AttemptKey, Instant, Occurrence, RunId, Settlement, State, TimerKey, TimerName};
use serde_json::{Value, json};

use crate::{now, started, step_at};

/// The six joins, by name (foundations §2.2).
const JOINS: [&str; 6] = [
    "all_success",
    "none_failed_min_one_success",
    "all_done",
    "any_success",
    "any_failed",
    "all_failed",
];

/// A generated case: a checked graph, the occurrences that arrive for its run in their order, each with the instant at which it is recorded, the first a start, and the document's count of nodes.
#[derive(Clone, Debug)]
pub(super) struct Case {
    pub(super) graph: Graph,
    pub(super) occurrences: Vec<(Occurrence, Instant)>,
    pub(super) nodes: usize,
}

/// A generated document: the document, its count of triggers and of nodes, and the ids of its waits in the order in which they were made.
type Document = (Value, usize, usize, Vec<String>);

/// The texts of the expressions that a generated transform's value holds, each of which reads `input`, the node `{first}` or `{last}` before it, or nothing, by the text that stands in their place. Some give a value, some give none, and some fail as they run: `$number` always, and `+` where `input.a` is no number and is there.
const EXPRESSIONS: [&str; 7] = [
    "input",
    "steps.{first}.output",
    "$number(\"x\")",
    "input.a + 1",
    "{\"ok\": steps.{last}.successful, \"at\": $string(now), \"run\": run.id & space & run.depth}",
    "input.none",
    "$keys($)",
];

/// Returns a transform's value: the literal `literal`, or, where `expression` is given, the expression at that place of [`EXPRESSIONS`], whose reads of a node name `first` and `last`, written alone, inside an object or inside a list, by the place's remainder.
fn transform_value(literal: Value, expression: Option<usize>, first: &str, last: &str) -> Value {
    let Some(place) = expression else {
        return literal;
    };
    let text = EXPRESSIONS[place % EXPRESSIONS.len()]
        .replace("{first}", first)
        .replace("{last}", last);
    let expression = json!({"$expr": text});
    match place / EXPRESSIONS.len() % 3 {
        0 => expression,
        1 => json!({"k": expression, "literal": literal}),
        _ => json!([expression, literal]),
    }
}

/// Returns an output: the literal `literal`, or, where `expression` is given, one that reads the run's first trigger and node, that gives no value, or that fails as it runs, by its place.
fn output_value(literal: Value, expression: Option<usize>) -> Value {
    match expression.map(|place| place % 4) {
        None => literal,
        Some(0) => {
            json!({"event": {"$expr": "steps.t0.output.event"}, "t0": {"$expr": "steps.t0"}})
        }
        Some(1) => json!({"$expr": "input.none"}),
        Some(2) => json!([{"$expr": "$number(\"x\")"}]),
        Some(_) => json!({"$expr": "$keys(steps)"}),
    }
}

/// Returns documents of one to three triggers and up to eight nodes after them, each a transform whose value is a literal of any form or one that holds an expression, which may say `on_error: continue`, or a wait of a literal `duration_seconds`, each after any of the nodes before it in an order that has no cycle, with a join where it has more than one in-edge, the nodes written in any order, and an output that is a literal, holds an expression or is left out.
fn documents() -> impl Strategy<Value = Document> {
    (1_usize..=3, 0_usize..=8)
        .prop_flat_map(|(triggers, after)| {
            let reads: Vec<_> = (0..after)
                .map(|index| vec(any::<bool>(), triggers + index))
                .collect();
            (
                Just(triggers),
                reads,
                vec(0..JOINS.len(), after),
                vec(proptest::option::of(1_u32..=2_592_000), after),
                vec(
                    (
                        values(),
                        proptest::option::of(0..EXPRESSIONS.len() * 3),
                        any::<bool>(),
                    ),
                    after,
                ),
                Just((0..triggers + after).collect::<Vec<_>>()).prop_shuffle(),
                proptest::option::of((values(), proptest::option::of(0_usize..4))),
            )
        })
        .prop_map(|(triggers, reads, joins, waits, values, order, output)| {
            let id = |index: usize| {
                if index < triggers {
                    format!("t{index}")
                } else {
                    format!("n{}", index - triggers)
                }
            };
            let mut nodes: Vec<Value> = (0..triggers)
                .map(|index| json!({"id": id(index), "kind": "on_start@1"}))
                .collect();
            let (mut edges, mut wait_ids) = (Vec::new(), Vec::new());
            for (index, (((read, join), wait), value)) in
                reads.iter().zip(&joins).zip(waits).zip(values).enumerate()
            {
                let me = triggers + index;
                let from: Vec<usize> = (read.iter().enumerate())
                    .filter(|(_, reads)| **reads)
                    .map(|(from, _)| from)
                    .collect();
                edges.extend(
                    from.iter()
                        .map(|from| json!({"from": id(*from), "to": id(me)})),
                );
                let (literal, expression, continues) = value;
                let mut node = if let Some(seconds) = wait {
                    wait_ids.push(id(me));
                    json!({"id": id(me), "kind": "wait@1", "with": {"duration_seconds": seconds}})
                } else {
                    let (first, last) = (
                        from.first().map_or_else(String::new, |from| id(*from)),
                        from.last().map_or_else(String::new, |from| id(*from)),
                    );
                    let value = transform_value(literal, expression, &first, &last);
                    let mut node =
                        json!({"id": id(me), "kind": "transform@1", "with": {"value": value}});
                    if continues {
                        node["on_error"] = json!("continue");
                    }
                    node
                };
                if from.len() > 1 {
                    node["join"] = json!(JOINS[*join]);
                }
                nodes.push(node);
            }
            let count = nodes.len();
            let nodes: Vec<Value> = order.iter().map(|index| nodes[*index].clone()).collect();
            let mut document =
                json!({"kinegraph": 1, "name": "generated", "nodes": nodes, "edges": edges});
            if let Some((literal, expression)) = output {
                document["output"] = output_value(literal, expression);
            }
            (document, triggers, count, wait_ids)
        })
}

/// An occurrence that may arrive after a start: one of any key, or the timer of a wait, by its place among the document's waits.
#[derive(Clone, Debug)]
enum Later {
    /// Another start of the run, a timer that fired or an attempt that settled, under a key of any text.
    Any(Box<Occurrence>),
    /// The `timer_fired` of the wait at this place, counted around the document's waits.
    Fire(usize),
}

/// Returns occurrences that may arrive after a start: another start of the run, a timer that fired and an attempt that settled, each under a key of any text, and the timer of one of the document's waits, which may fire more than once.
fn later() -> impl Strategy<Value = Later> {
    prop_oneof![
        values().prop_map(|event| Later::Any(Box::new(started("t0", event)))),
        "(?s).{0,6}"
            .prop_map(|key| Later::Any(Box::new(Occurrence::TimerFired { key: TimerKey(key) }))),
        ("(?s).{0,6}", values()).prop_map(|(key, result)| Later::Any(Box::new(
            Occurrence::AttemptSettled {
                key: AttemptKey(key),
                settlement: Settlement::Result(result)
            }
        ))),
        any::<usize>().prop_map(Later::Fire),
        any::<usize>().prop_map(Later::Fire),
    ]
}

/// Returns the `timer_fired` of the wait `node`'s first timer in the run `r1`.
fn fire(node: &str) -> Occurrence {
    let key = timer_key(
        &RunId("r1".to_owned()),
        &Name(node.to_owned()),
        &root_tag(),
        TimerName::Wait,
        NonZeroU32::MIN,
    );
    Occurrence::TimerFired { key }
}

/// Returns generated cases whose documents the check takes: the run starts from one of its triggers with an event of any form; up to four later occurrences arrive, among them the timers of its waits; and then every wait's timer fires, in the order in which the waits were made, which puts each after the nodes that it reads, so that every run ends. Each occurrence is recorded an hour after the one before it.
pub(super) fn cases() -> impl Strategy<Value = Case> {
    (documents(), any::<usize>(), values(), vec(later(), 0..5)).prop_filter_map(
        "a document that the check takes",
        |((document, triggers, nodes, waits), pick, event, later)| {
            let graph = check::check(
                &check::parse(&document.to_string(), None).ok()?,
                &check::LockFile::empty(),
            )
            .ok()?;
            let mut occurrences = vec![started(&format!("t{}", pick % triggers), event)];
            for later in later {
                match later {
                    Later::Any(occurrence) => occurrences.push(*occurrence),
                    Later::Fire(place) if !waits.is_empty() => {
                        occurrences.push(fire(&waits[place % waits.len()]));
                    }
                    Later::Fire(_) => {}
                }
            }
            occurrences.extend(waits.iter().map(|wait| fire(wait)));
            let mut at = now();
            let occurrences = occurrences
                .into_iter()
                .map(|occurrence| {
                    let recorded = (occurrence, at);
                    at = at.later_by(Duration::from_hours(1));
                    recorded
                })
                .collect();
            Some(Case {
                graph,
                occurrences,
                nodes,
            })
        },
    )
}

/// Returns the steps that `occurrences` make, each of the state that the one before it gave, from `from`, with the state before each.
pub(super) fn steps(
    graph: &Graph,
    occurrences: &[(Occurrence, Instant)],
    from: Option<State>,
) -> Vec<(Option<State>, Step)> {
    let mut state = from;
    let mut steps = Vec::new();
    for (occurrence, at) in occurrences {
        let made = step_at(graph, state.as_ref(), occurrence, *at).unwrap();
        steps.push((state.clone(), made.clone()));
        state = Some(made.state);
    }
    steps
}
