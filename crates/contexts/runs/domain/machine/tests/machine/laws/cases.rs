// SPDX-License-Identifier: Apache-2.0
//! The cases that the laws are checked over: generated documents of triggers, transforms whose values are literals or expressions, some of which fail as they run, switches under either mode, with a default port or none, whose guards are expressions and predicates that hold, do not hold or cannot be evaluated, waits of literal durations, and effects and mounted processes whose configurations are expressions, and receives, of which [`receiving`] says what each takes, each checked into its graph beside a lock file that holds the two kinds of its effects and its mounted processes, with the occurrences that start a run and then arrive for it, which [`arriving`] draws; and the steps that they make.

mod arriving;
mod receiving;

use std::collections::BTreeSet;
use std::time::Duration;

use check::Graph;
use graphs::Join;
use graphs::bounds::{LEAST_WAIT_SECONDS, MOST_WAIT_SECONDS};
use json_strategies::values;
use kinegraph_machine::Step;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use runs::{Instant, Occurrence, State, Tag};
use serde_json::{Value, json};

use crate::{lock_file, now, started, step_at};
use arriving::{Later, at_last, later};
use receiving::{Receive, Regions, receives};

/// A generated case: a checked graph, the occurrences that arrive for its run in their order, each with the instant at which it is recorded, the first a start, and the document's regions.
#[derive(Clone, Debug)]
pub(crate) struct Case {
    pub(crate) graph: Graph,
    pub(crate) occurrences: Vec<(Occurrence, Instant)>,
    pub(super) regions: Regions,
}

/// A generated document: what it is written as, its count of triggers, the ids of its receives, its regions, and its waits, its effects and its mounted processes in the order in which they were made.
#[derive(Clone, Debug)]
struct Document {
    written: Value,
    triggers: usize,
    receives: Vec<String>,
    regions: Regions,
    timed: Vec<Timed>,
}

/// A node whose firing waits for an occurrence: a wait, for its timer, an effect, for its attempts' settlements, or a mounted process, for an emission of its work or its attempt's settlement, by its id.
#[derive(Clone, Debug)]
enum Timed {
    Wait(String),
    Effect(String),
    Mounted(String),
}

impl Timed {
    /// Returns the node's id.
    fn node(&self) -> &str {
        match self {
            Self::Wait(node) | Self::Effect(node) | Self::Mounted(node) => node,
        }
    }
}

/// A firing that may wait for an occurrence: its node, and its tag.
#[derive(Clone, Debug)]
struct Due {
    timed: Timed,
    tag: Tag,
}

/// The most attempts that a generated effect's node says.
const MOST_ATTEMPTS: u32 = 3;

/// Returns the manifests of the effect `shop.act`, whose `main` emits an object, and of the mounted process `shop.hold`, which closes on `done`, with an object, or on `left`, with any value: every generated effect and mounted process is of one of them. The configuration of each takes at `v` an expression of any type and at `n` an integer; and each states `shop.busy`, and `shop.bad`, whose `details` require `why`.
fn manifests() -> [Value; 2] {
    let act = json!({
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
    });
    let mut hold = act.clone();
    hold["kind"] = json!("shop.hold");
    hold["shape"] = json!("process");
    hold["runner"] = json!("temporal");
    hold["timeout_seconds"] = json!(60);
    hold["ports"] = json!({
        "done": {"closes": true, "schema": {"type": "object"}},
        "left": {"closes": true, "schema": {}}
    });
    [act, hold]
}

/// The ports of a generated mounted process, which edges leave it by: the two of its kind, and `failed`.
const HELD: [&str; 3] = ["done", "left", "failed"];

/// Returns the configuration of an effect or a mounted process: `v`, the expression at `expression`'s place of [`EXPRESSIONS`], whose reads of a node name `first` and `last`; and by `n`'s place, no `n`, an `n` that passes, or one that does not.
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

/// What [`documents`] draws of an effect or a mounted process: the effect's attempts, the places of its configuration's expression and of its `n`, and whether it is a mounted process.
type Outside = (u32, usize, usize, bool);

/// Returns the node `id`: a wait where `wait` is given, else an effect or a mounted process where `outside` is, else a transform of `value`, with its `on_error: continue` where it says so; each of whose reads of a node name `first` and `last`; beside what its firing waits for, where it waits.
fn node(
    id: String,
    wait: Option<u32>,
    outside: Option<Outside>,
    value: (Value, Option<usize>, bool),
    first: &str,
    last: &str,
) -> (Value, Option<Timed>) {
    let (literal, expression, continues) = value;
    if let Some(seconds) = wait {
        let node = json!({"id": id, "kind": "wait@1", "with": {"duration_seconds": seconds}});
        return (node, Some(Timed::Wait(id)));
    }
    let (mut node, waits_for) = if let Some((attempts, expression, n, mounted)) = outside {
        let with = configuration(expression, n, first, last);
        if mounted {
            let node = json!({"id": id, "kind": "shop.hold@1", "with": with});
            (node, Some(Timed::Mounted(id)))
        } else {
            let retry = json!({"attempts": attempts, "first_seconds": 0.5});
            let node = json!({"id": id, "kind": "shop.act@1", "with": with, "retry": retry});
            (node, Some(Timed::Effect(id)))
        }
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

/// Returns the edge from the node at `from` to the node at `me`, whose ids `id` gives: where `from` is a switch, one of `chose`'s, it leaves one of three ports, `p0`, `p1` or `p2`, and where it is a mounted process, one of `held`, one of [`HELD`]'s, by the two places.
fn edge(
    chose: &[(usize, Switch, String)],
    held: &[usize],
    id: &impl Fn(usize) -> String,
    from: usize,
    me: usize,
) -> Value {
    let mut edge = json!({"from": id(from), "to": id(me)});
    if chose.iter().any(|(switch, _, _)| *switch == from) {
        edge["port"] = json!(format!("p{}", (from + me) % 3));
    }
    if held.contains(&from) {
        edge["port"] = json!(HELD[(from + me) % HELD.len()]);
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

/// Returns documents of one to three triggers, up to two receives and up to eight nodes after them, each a transform whose value is a literal of any form or one that holds an expression, a switch of [`switch_configuration`]'s, which a transform stands for where no edge leaves it, an effect of `shop.act`, of one to three attempts, most often one, or a mounted process of `shop.hold`, whose configuration is expressions, each of which may say `on_error: continue`, or a wait of a literal `duration_seconds`, each after any of the nodes before it in an order that has no cycle, with a join where it has more than one in-edge, and, in half of the documents that have a receive, a wait after every trigger that holds a run open for its messages; the nodes written in any order, and an output that is a literal, holds an expression or is left out.
fn documents() -> impl Strategy<Value = Document> {
    (1_usize..=3, receives(), 0_usize..=8)
        .prop_flat_map(|(triggers, receives, after)| {
            let before = triggers + receives.len();
            let reads: Vec<_> = (0..after)
                .map(|index| vec(any::<bool>(), before + index))
                .collect();
            (
                (Just(triggers), Just(receives), any::<bool>()),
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
                        any::<bool>(),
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
                Just((0..before + after).collect::<Vec<_>>()).prop_shuffle(),
                proptest::option::of((values(), proptest::option::of(0_usize..4))),
            )
        })
        .prop_map(assembled)
}

/// What [`documents`] draws of a document: its count of triggers, its receives, and whether it has the wait that holds its runs open; for each node after them, the nodes before it that it reads, its join, a wait's seconds, what is drawn of an effect or a mounted process, a transform's value, and a switch; the order in which the nodes are written; and its output.
type Drawn = (
    (usize, Vec<Receive>, bool),
    Vec<Vec<bool>>,
    Vec<usize>,
    Vec<Option<u32>>,
    Vec<Option<Outside>>,
    Vec<(Value, Option<usize>, bool)>,
    Vec<Option<Switch>>,
    Vec<usize>,
    Option<(Value, Option<usize>)>,
);

/// Returns the id of the node made at the place `index` of a document of `triggers` triggers, then `receives` receives, and then its other nodes.
fn id_at(index: usize, triggers: usize, receives: usize) -> String {
    let before = triggers + receives;
    if index < triggers {
        format!("t{index}")
    } else if index < before {
        format!("r{}", index - triggers)
    } else {
        format!("n{}", index - before)
    }
}

/// Configures each of `nodes` that is a switch, one of `chose`'s, by the ports that `edges` leave it by, and makes a transform of one that no edge leaves.
fn configure_switches(nodes: &mut [Value], edges: &[Value], chose: &[(usize, Switch, String)]) {
    for (me, switch, first) in chose {
        let node = &mut nodes[*me];
        let ports = ports(edges, node["id"].as_str().unwrap());
        node["with"] = if ports.is_empty() {
            node["kind"] = json!("transform@1");
            json!({"value": 1})
        } else {
            switch_configuration(switch, &ports, first)
        };
    }
}

/// Returns the document that `drawn` says, with its counts and what its nodes wait for: a switch's ports are those that the edges after it leave, and a switch that no edge leaves is a transform instead.
fn assembled(drawn: Drawn) -> Document {
    let (
        (triggers, receives, open),
        reads,
        joins,
        waits,
        outsides,
        values,
        switches,
        order,
        output,
    ) = drawn;
    let id = |index: usize| id_at(index, triggers, receives.len());
    let mut nodes: Vec<Value> = (0..triggers)
        .map(|index| json!({"id": id(index), "kind": "on_start@1"}))
        .collect();
    let receiving: Vec<String> = (triggers..triggers + receives.len()).map(&id).collect();
    nodes.extend(
        (receiving.iter().zip(&receives)).map(|(id, receive)| receiving::node(id, *receive)),
    );
    let before = nodes.len();
    let (mut edges, mut timed) = (Vec::new(), Vec::new());
    let (mut chose, mut held) = (Vec::new(), Vec::new());
    for (index, (((((read, join), wait), outside), value), switch)) in (reads.iter().zip(&joins))
        .zip(waits)
        .zip(outsides)
        .zip(values)
        .zip(switches)
        .enumerate()
    {
        let me = before + index;
        let from: Vec<usize> = (read.iter().enumerate())
            .filter(|(_, reads)| **reads)
            .map(|(from, _)| from)
            .collect();
        edges.extend(from.iter().map(|from| edge(&chose, &held, &id, *from, me)));
        let (first, last) = (
            from.first().map_or_else(String::new, |from| id(*from)),
            from.last().map_or_else(String::new, |from| id(*from)),
        );
        let switch = switch.filter(|_| wait.is_none() && outside.is_none());
        let (mut node, waits_for) = node(id(me), wait, outside, value, &first, &last);
        if let Some(Timed::Mounted(_)) = waits_for {
            held.push(me);
        }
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
    configure_switches(&mut nodes, &edges, &chose);
    let mut ids: Vec<String> = (0..nodes.len()).map(&id).collect();
    let mut nodes: Vec<Value> = order.iter().map(|index| nodes[*index].clone()).collect();
    if open && !receives.is_empty() {
        let after =
            (0..triggers).map(|trigger| json!({"from": id(trigger), "to": receiving::OPEN}));
        edges.extend(after);
        nodes.push(receiving::open());
        ids.push(receiving::OPEN.to_owned());
        timed.push(Timed::Wait(receiving::OPEN.to_owned()));
    }
    let regions = Regions::new(&ids, &receiving, &edges);
    let mut written = json!({"kinegraph": 1, "name": "generated", "nodes": nodes, "edges": edges});
    if let Some((literal, expression)) = output {
        written["output"] = output_value(literal, expression);
    }
    Document {
        written,
        triggers,
        receives: receiving,
        regions,
        timed,
    }
}

/// Returns generated cases whose documents the check takes beside a lock file that holds [`manifests`]: the run starts from one of its triggers with an event of any form; up to seven times one later occurrence or two arrive, as [`later`] draws them; and then, in the order in which the waits, the effects and the mounted processes were made, which puts each after the nodes that it reads, what [`at_last`] gives of each under each tag that it may fire under, which settles it, so that every run ends. Each occurrence is recorded an hour after the one before it.
pub(crate) fn cases() -> impl Strategy<Value = Case> {
    let lock_file = lock_file(&manifests());
    let finals = vec(any::<usize>(), 3 * 8);
    (
        documents(),
        any::<usize>(),
        values(),
        vec(later(), 0..8),
        finals,
    )
        .prop_filter_map(
            "a document that the check takes",
            move |(document, pick, event, later, finals)| {
                let text = document.written.to_string();
                let graph = check::check(&check::parse(&text, None).ok()?, &lock_file).ok()?;
                Some(Case {
                    graph,
                    occurrences: arriving(&document, pick, event, later.concat(), finals),
                    regions: document.regions,
                })
            },
        )
}

/// Returns the occurrences that arrive for a run of `document`, each with its instant: its start with `event`, from the trigger at the place `pick`; those of `later`; and those that settle what waits, drawn from `finals`.
fn arriving(
    document: &Document,
    pick: usize,
    event: Value,
    later: Vec<Later>,
    finals: Vec<usize>,
) -> Vec<(Occurrence, Instant)> {
    let messages: BTreeSet<(String, String)> = (later.iter())
        .filter_map(|later| later.message(&document.receives))
        .collect();
    let due: Vec<Due> = (document.timed.iter())
        .flat_map(|timed| document.regions.due(timed, &messages))
        .collect();
    let mut occurrences = vec![started(&format!("t{}", pick % document.triggers), event)];
    occurrences.extend((later.into_iter()).filter_map(|later| later.of(&due, &document.receives)));
    let mut finals = finals.into_iter().cycle();
    for due in &due {
        occurrences.extend(at_last(due, &mut finals));
    }
    let hours = std::iter::successors(Some(now()), |at| Some(at.later_by(Duration::from_hours(1))));
    occurrences.into_iter().zip(hours).collect()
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
