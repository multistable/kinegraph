// SPDX-License-Identifier: Apache-2.0
//! The cases that the laws are checked over: generated documents of triggers, transforms whose values are literals or expressions, some of which fail as they run, switches under either mode, with a default port or none, whose guards are expressions and predicates that hold, do not hold or cannot be evaluated, waits of literal durations, and effects whose configurations are expressions, each checked into its graph beside a lock file that holds the effects' kind, with the occurrences that start a run and then arrive for it, its waits' timers and its effects' settlements among them; and the steps that they make.

use std::time::Duration;

use check::Graph;
use graphs::Join;
use graphs::bounds::{LEAST_WAIT_SECONDS, MOST_WAIT_SECONDS};
use json_strategies::values;
use kinegraph_machine::Step;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use runs::{
    AttemptKey, Error, Failure, Found, Instant, Made, Occurrence, Pointer, Settled, Settlement,
    State, TimerKey, Violation,
};
use serde_json::{Value, json};

use crate::{attempt_settled_as, lock_file, now, started, step_at, wait_timer};

/// A generated case: a checked graph, the occurrences that arrive for its run in their order, each with the instant at which it is recorded, the first a start, and the document's count of nodes.
#[derive(Clone, Debug)]
pub(crate) struct Case {
    pub(crate) graph: Graph,
    pub(crate) occurrences: Vec<(Occurrence, Instant)>,
    pub(super) nodes: usize,
}

/// A generated document: the document, its count of triggers and of nodes, and the ids of its waits and its effects in the order in which they were made, each with what it is.
type Document = (Value, usize, usize, Vec<Timed>);

/// A node whose firing waits for an occurrence: a wait, for its timer, or an effect, for its attempts' settlements, by its id.
#[derive(Clone, Debug)]
enum Timed {
    Wait(String),
    Effect(String),
}

/// The most attempts that a generated effect's node says.
const MOST_ATTEMPTS: u32 = 3;

/// Returns the manifest of the effect `shop.act` that every generated effect is of: its configuration's `v` takes an expression of any type and `n` an integer; `main` emits an object; it states `shop.busy`, and `shop.bad`, whose `details` require `why`.
pub(super) fn manifest() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.act",
        "version": "1",
        "shape": "effect",
        "description": "Act.",
        "config": {
            "type": "object",
            "properties": {
                "v": {"x-takes": "expression"},
                "n": {"type": "integer", "x-takes": "expression"}
            },
            "additionalProperties": false
        },
        "ports": {"main": {"schema": {"type": "object"}}},
        "failures": {
            "shop.busy": {"description": "Busy."},
            "shop.bad": {"description": "Bad.", "details": {"type": "object", "required": ["why"]}}
        }
    })
}

/// Returns an effect's configuration: `v`, the expression at `expression`'s place of [`EXPRESSIONS`], whose reads of a node name `first` and `last`; and by `n`'s place, no `n`, an `n` that passes, or one that does not.
fn configuration(expression: usize, n: usize, first: &str, last: &str) -> Value {
    let text = EXPRESSIONS[expression % EXPRESSIONS.len()]
        .replace("{first}", first)
        .replace("{last}", last);
    let mut with = json!({"v": {"$expr": text}});
    match n % 3 {
        0 => {}
        1 => with["n"] = json!({"$expr": "1"}),
        _ => with["n"] = json!({"$expr": "\"one\""}),
    }
    with
}

/// The texts of the expressions that a generated transform's value holds, each of which reads `input`, the node `{first}` or `{last}` before it, or nothing, by the text that stands in their place, a node at each of the five fields at which it is read (document §4) among them. Some give a value, some give none, and some fail as they run: `$number` always, and `+` where `input.a` is no number and is there.
const EXPRESSIONS: [&str; 7] = [
    "input",
    "steps.{first}.output",
    "$number(\"x\")",
    "input.a + 1",
    "{\"ok\": steps.{last}.successful, \"skipped\": steps.{last}.skipped, \"failed\": steps.{last}.upstream_failed, \"error\": steps.{last}.error, \"at\": $string(now), \"run\": run.id & space & run.depth}",
    "input.none",
    "$keys(steps.{last}.output)",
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

/// Returns an output: the literal `literal`, or, where `expression` is given, one that reads the run's first trigger at each of the five fields at which a node is read, that gives no value, that fails as it runs, or that reads the keys of the input, by its place.
fn output_value(literal: Value, expression: Option<usize>) -> Value {
    match expression.map(|place| place % 4) {
        None => literal,
        Some(0) => {
            json!({"event": {"$expr": "steps.t0.output.event"}, "t0": {"$expr": "{\"ok\": steps.t0.successful, \"skipped\": steps.t0.skipped, \"failed\": steps.t0.upstream_failed, \"error\": steps.t0.error}"}})
        }
        Some(1) => json!({"$expr": "input.none"}),
        Some(2) => json!([{"$expr": "$number(\"x\")"}]),
        Some(_) => json!({"$expr": "$keys(input)"}),
    }
}

/// The guards of a generated switch's cases, each of which reads `input`, the node `{first}` before it, or nothing: some hold, some do not, `false` never, and some cannot be evaluated: `$number` never, and `input.a` where it is no boolean.
const GUARDS: [&str; 8] = [
    r#"{"$expr": "true"}"#,
    r#"{"$expr": "false"}"#,
    r#"{"$expr": "input.a = 1"}"#,
    r#"{"$expr": "$number(\"x\") = 1"}"#,
    r#"{"$expr": "input.a"}"#,
    r#"{"$expr": "steps.{first}.successful"}"#,
    r#"{"op": "is_truthy", "subject": "input.a"}"#,
    r#"{"op": "exists", "subject": "steps.{first}.output"}"#,
];

/// A generated switch: whether its mode is `all_matches`, whether it states a default port, and the places in [`GUARDS`] of its cases' guards, taken in turn.
type Switch = (bool, bool, Vec<usize>);

/// Returns the configuration of a switch whose ports are `ports`, each of which an edge leaves, in order: where it states a default, the last port is its default and the others, or the one where it is alone, are its cases; else each is a case. Each case's guard is the next of `switch`'s places in [`GUARDS`], whose reads of a node name `first`.
fn switch_configuration(switch: &Switch, ports: &[String], first: &str) -> Value {
    let (all_matches, default, guards) = switch;
    let cases = match ports.split_last() {
        Some((last, rest)) if *default && !rest.is_empty() => (rest, Some(last)),
        Some((last, _)) if *default => (ports, Some(last)),
        Some(_) | None => (ports, None),
    };
    let (cases, default_port) = cases;
    let cases: Vec<Value> = (cases.iter().enumerate())
        .map(|(index, port)| {
            let guard =
                GUARDS[guards[index % guards.len()] % GUARDS.len()].replace("{first}", first);
            json!({"port": port, "when": serde_json::from_str::<Value>(&guard).unwrap()})
        })
        .collect();
    let mut with =
        json!({"cases": cases, "mode": if *all_matches { "all_matches" } else { "first_match" }});
    if let Some(port) = default_port {
        with["default_port"] = json!(port);
    }
    with
}

/// Returns the node `id`: a wait where `wait` is given, else an effect where `effect` is, else a transform of `value`, with its `on_error: continue` where it says so; each of whose reads of a node name `first` and `last`; beside what its firing waits for, where it waits.
fn node(
    id: String,
    wait: Option<u32>,
    effect: Option<(u32, usize, usize)>,
    value: (Value, Option<usize>, bool),
    first: &str,
    last: &str,
) -> (Value, Option<Timed>) {
    let (literal, expression, continues) = value;
    if let Some(seconds) = wait {
        let node = json!({"id": id, "kind": "wait@1", "with": {"duration_seconds": seconds}});
        return (node, Some(Timed::Wait(id)));
    }
    let (mut node, waits_for) = if let Some((attempts, expression, n)) = effect {
        let with = configuration(expression, n, first, last);
        let retry = json!({"attempts": attempts, "first_seconds": 0.5});
        let node = json!({"id": id, "kind": "shop.act@1", "with": with, "retry": retry});
        (node, Some(Timed::Effect(id)))
    } else {
        let value = transform_value(literal, expression, first, last);
        (
            json!({"id": id, "kind": "transform@1", "with": {"value": value}}),
            None,
        )
    };
    if continues {
        node["on_error"] = json!("continue");
    }
    (node, waits_for)
}

/// Returns the edge from the node at `from` to the node at `me`, whose ids `id` gives: where `from` is a switch, one of `chose`'s, it leaves one of three ports, `p0`, `p1` or `p2`, by the two places.
fn edge(
    chose: &[(usize, Switch, String)],
    id: &impl Fn(usize) -> String,
    from: usize,
    me: usize,
) -> Value {
    let mut edge = json!({"from": id(from), "to": id(me)});
    if chose.iter().any(|(switch, _, _)| *switch == from) {
        edge["port"] = json!(format!("p{}", (from + me) % 3));
    }
    edge
}

/// Returns the ports that the edges `edges` leave the node `node` by, each once, in order.
fn ports(edges: &[Value], node: &str) -> Vec<String> {
    let ports: std::collections::BTreeSet<String> = (edges.iter())
        .filter(|edge| edge["from"] == node)
        .filter_map(|edge| edge["port"].as_str().map(str::to_owned))
        .collect();
    ports.into_iter().collect()
}

/// Returns documents of one to three triggers and up to eight nodes after them, each a transform whose value is a literal of any form or one that holds an expression, a switch of [`switch_configuration`]'s, which a transform stands for where no edge leaves it, an effect of `shop.act`, of one to three attempts, most often one, whose configuration is expressions, either of which may say `on_error: continue`, or a wait of a literal `duration_seconds`, each after any of the nodes before it in an order that has no cycle, with a join where it has more than one in-edge, the nodes written in any order, and an output that is a literal, holds an expression or is left out.
fn documents() -> impl Strategy<Value = Document> {
    (1_usize..=3, 0_usize..=8)
        .prop_flat_map(|(triggers, after)| {
            let reads: Vec<_> = (0..after)
                .map(|index| vec(any::<bool>(), triggers + index))
                .collect();
            (
                Just(triggers),
                reads,
                vec(0..Join::ALL.len(), after),
                vec(
                    proptest::option::of(LEAST_WAIT_SECONDS..=MOST_WAIT_SECONDS),
                    after,
                ),
                vec(
                    proptest::option::of((
                        prop_oneof![2 => Just(1), 1 => 2..=MOST_ATTEMPTS],
                        0..EXPRESSIONS.len(),
                        0_usize..3,
                    )),
                    after,
                ),
                vec(
                    (
                        values(),
                        proptest::option::of(0..EXPRESSIONS.len() * 3),
                        any::<bool>(),
                    ),
                    after,
                ),
                vec(
                    prop_oneof![
                        3 => Just(None),
                        1 => (any::<bool>(), any::<bool>(), vec(0..GUARDS.len(), 3)).prop_map(Some),
                    ],
                    after,
                ),
                Just((0..triggers + after).collect::<Vec<_>>()).prop_shuffle(),
                proptest::option::of((values(), proptest::option::of(0_usize..4))),
            )
        })
        .prop_map(assembled)
}

/// What [`documents`] draws of a document: its count of triggers; for each node after them, the nodes before it that it reads, its join, a wait's seconds, an effect's attempts and configuration, a transform's value, and a switch; the order in which the nodes are written; and its output.
type Drawn = (
    usize,
    Vec<Vec<bool>>,
    Vec<usize>,
    Vec<Option<u32>>,
    Vec<Option<(u32, usize, usize)>>,
    Vec<(Value, Option<usize>, bool)>,
    Vec<Option<Switch>>,
    Vec<usize>,
    Option<(Value, Option<usize>)>,
);

/// Returns the document that `drawn` says, with its counts and what its nodes wait for: a switch's ports are those that the edges after it leave, and a switch that no edge leaves is a transform instead.
fn assembled(drawn: Drawn) -> Document {
    let (triggers, reads, joins, waits, effects, values, switches, order, output) = drawn;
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
    let (mut edges, mut timed, mut chose) = (Vec::new(), Vec::new(), Vec::new());
    for (index, (((((read, join), wait), effect), value), switch)) in (reads.iter().zip(&joins))
        .zip(waits)
        .zip(effects)
        .zip(values)
        .zip(switches)
        .enumerate()
    {
        let me = triggers + index;
        let from: Vec<usize> = (read.iter().enumerate())
            .filter(|(_, reads)| **reads)
            .map(|(from, _)| from)
            .collect();
        edges.extend(from.iter().map(|from| edge(&chose, &id, *from, me)));
        let (first, last) = (
            from.first().map_or_else(String::new, |from| id(*from)),
            from.last().map_or_else(String::new, |from| id(*from)),
        );
        let switch = switch.filter(|_| wait.is_none() && effect.is_none());
        let (mut node, waits_for) = node(id(me), wait, effect, value, &first, &last);
        if let Some(switch) = switch {
            node["kind"] = json!("switch@1");
            chose.push((me, switch, first));
        }
        timed.extend(waits_for);
        if from.len() > 1 {
            node["join"] = json!(Join::ALL[*join].word());
        }
        nodes.push(node);
    }
    for (me, switch, first) in &chose {
        let ports = ports(&edges, &id(*me));
        nodes[*me]["with"] = if ports.is_empty() {
            nodes[*me]["kind"] = json!("transform@1");
            json!({"value": 1})
        } else {
            switch_configuration(switch, &ports, first)
        };
    }
    let count = nodes.len();
    let nodes: Vec<Value> = order.iter().map(|index| nodes[*index].clone()).collect();
    let mut document = json!({"kinegraph": 1, "name": "generated", "nodes": nodes, "edges": edges});
    if let Some((literal, expression)) = output {
        document["output"] = output_value(literal, expression);
    }
    (document, triggers, count, timed)
}

/// An occurrence that may arrive after a start: one of any key, the timer of a wait, by its place among the document's waits, or a settlement of an effect's attempt.
#[derive(Clone, Debug)]
enum Later {
    /// Another start of the run, a timer that fired or an attempt that settled, under a key of any text.
    Any(Box<Occurrence>),
    /// The `timer_fired` of the wait at this place, counted around the document's waits and effects.
    Fire(usize),
    /// The settlement, by its place among [`settlement`]'s, of the attempt of this number at the job of the effect at this place, counted around the document's waits and effects.
    Settle(usize, u32, usize),
}

/// Returns a settlement by its place: a result that passes, two that do not, and, each once saying that it may be tried again and once that it may not, a `shop.busy`, a `shop.bad` with no `details`, which does not pass, and a failure of a type that the kind does not state; a `shop.busy` and a `shop.lost` that each name a wait of 90 seconds; an `attempt.crashed`, a type that a library makes, which may be tried again; and two failures that the engine made, an `attempt.lost`, which may be tried again, and a `failure.violated` that says it may not.
fn settlement(place: usize) -> Settled {
    let given = |error_type: &str, retryable: bool, wait: Option<u64>| Failure {
        error: Error {
            error_type: graphs::ErrorType(error_type.to_owned()),
            message: "It failed.".to_owned(),
            details: None,
        },
        retryable,
        retry_after_seconds: wait.map(Duration::from_secs),
    };
    let failure = |error_type: &str, retryable: bool, wait: Option<u64>| {
        Settled::Given(Settlement::Failure(given(error_type, retryable, wait)))
    };
    let by_the_engine = |failure: Failure| Settled::Made(Made::new(failure).unwrap());
    match place % 14 {
        0 => Settled::Given(Settlement::Result(json!({}))),
        1 => Settled::Given(Settlement::Result(json!(5))),
        2 => failure("shop.busy", true, None),
        3 => failure("shop.busy", false, None),
        4 => failure("shop.bad", true, None),
        5 => failure("shop.bad", false, None),
        6 => failure("shop.lost", true, None),
        7 => failure("shop.lost", false, None),
        8 => failure("shop.busy", true, Some(90)),
        9 => failure("shop.lost", true, Some(90)),
        10 => Settled::Given(Settlement::Result(json!([]))),
        11 => failure("attempt.crashed", true, None),
        12 => by_the_engine(given("attempt.lost", true, None)),
        _ => {
            let mut violated = given("failure.violated", false, None);
            violated.error.details = Some(
                Violation {
                    at: Pointer::root().key("type"),
                    expected: "a stated error type".to_owned(),
                    found: Found::String,
                }
                .details(),
            );
            by_the_engine(violated)
        }
    }
}

/// Returns occurrences that may arrive after a start: another start of the run, a timer that fired and an attempt that settled, each under a key of any text, the timer of one of the document's waits, which may fire more than once, and, most often, a settlement of an effect's attempt, of its first more often than of another, which may settle more than once.
fn later() -> impl Strategy<Value = Later> {
    let attempt = prop_oneof![3 => Just(1), 1 => 1..=MOST_ATTEMPTS];
    prop_oneof![
        1 => values().prop_map(|event| Later::Any(Box::new(started("t0", event)))),
        1 => "(?s).{0,6}"
            .prop_map(|key| Later::Any(Box::new(Occurrence::TimerFired { key: TimerKey(key) }))),
        1 => ("(?s).{0,6}", values()).prop_map(|(key, result)| Later::Any(Box::new(
            Occurrence::AttemptSettled {
                key: AttemptKey(key),
                settlement: Settled::Given(Settlement::Result(result))
            }
        ))),
        2 => any::<usize>().prop_map(Later::Fire),
        3 => (any::<usize>(), attempt, any::<usize>())
            .prop_map(|(place, number, settled)| Later::Settle(place, number, settled)),
    ]
}

/// Returns generated cases whose documents the check takes beside a lock file that holds [`manifest`]: the run starts from one of its triggers with an event of any form; up to four later occurrences arrive, among them the timers of its waits and settlements of its effects' attempts; and then, in the order in which the waits and the effects were made, which puts each after the nodes that it reads, every wait's timer fires and each attempt of every effect, first to last, settles with a settlement of [`settlement`]'s, so that every run ends: after the last attempt that its node may make, a job is closed, whatever settled it. Each occurrence is recorded an hour after the one before it.
pub(crate) fn cases() -> impl Strategy<Value = Case> {
    let lock_file = lock_file(&[manifest()]);
    let finals = vec(any::<usize>(), 3 * 8);
    (
        documents(),
        any::<usize>(),
        values(),
        vec(later(), 0..5),
        finals,
    )
        .prop_filter_map(
            "a document that the check takes",
            move |((document, triggers, nodes, timed), pick, event, later, finals)| {
                let graph =
                    check::check(&check::parse(&document.to_string(), None).ok()?, &lock_file)
                        .ok()?;
                let mut occurrences = vec![started(&format!("t{}", pick % triggers), event)];
                for later in later {
                    let at =
                        |place: usize| (!timed.is_empty()).then(|| &timed[place % timed.len()]);
                    match later {
                        Later::Any(occurrence) => occurrences.push(*occurrence),
                        Later::Fire(place) => {
                            if let Some(Timed::Wait(wait)) = at(place) {
                                occurrences.push(Occurrence::TimerFired {
                                    key: wait_timer(wait),
                                });
                            }
                        }
                        Later::Settle(place, number, which) => {
                            if let Some(Timed::Effect(effect)) = at(place) {
                                occurrences.push(attempt_settled_as(
                                    effect,
                                    number,
                                    settlement(which),
                                ));
                            }
                        }
                    }
                }
                let mut finals = finals.into_iter().cycle();
                for timed in &timed {
                    match timed {
                        Timed::Wait(wait) => occurrences.push(Occurrence::TimerFired {
                            key: wait_timer(wait),
                        }),
                        Timed::Effect(effect) => {
                            for number in 1..=MOST_ATTEMPTS {
                                let which = settlement(finals.next().unwrap_or(0));
                                occurrences.push(attempt_settled_as(effect, number, which));
                            }
                        }
                    }
                }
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
pub(crate) fn steps(
    graph: &Graph,
    occurrences: &[(Occurrence, Instant)],
    from: Option<State>,
) -> Vec<(Option<State>, Step)> {
    let mut state = from;
    let mut steps = Vec::new();
    for (occurrence, at) in occurrences {
        let stepped = step_at(graph, state.as_ref(), occurrence, *at).unwrap();
        steps.push((state.clone(), stepped.clone()));
        state = Some(stepped.state);
    }
    steps
}
