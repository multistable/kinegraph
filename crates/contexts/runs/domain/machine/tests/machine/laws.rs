// SPDX-License-Identifier: Apache-2.0
//! The laws that a step starts to hold (foundations §4: L1 to L4, L10 and L11), over generated documents of triggers and literal transforms, each checked into its graph, and over sequences of occurrences that start a run and then arrive for it.

use check::Graph;
use json_strategies::values;
use kinegraph_machine::{Step, ending, move_phase};
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::test_runner::TestRunner;
use proptest::{prop_assert, prop_assert_eq};
use runs::{AttemptKey, Command, Ended, Occurrence, RunId, Settlement, State, Status, TimerKey};
use serde_json::{Value, json};

use crate::{started, step};

/// The six joins, by name (foundations §2.2).
const JOINS: [&str; 6] = [
    "all_success",
    "none_failed_min_one_success",
    "all_done",
    "any_success",
    "any_failed",
    "all_failed",
];

/// A generated case: a checked graph, the occurrences that arrive for its run in their order, the first a start, and the document's count of nodes.
#[derive(Clone, Debug)]
struct Case {
    graph: Graph,
    occurrences: Vec<Occurrence>,
    nodes: usize,
}

/// Returns documents of one to three triggers and up to eight transforms whose values are literals of every form, each transform after any of the nodes before it in an order that has no cycle, with a join where it has more than one in-edge, the nodes written in any order, and an output that is a literal or left out.
fn documents() -> impl Strategy<Value = (Value, usize, usize)> {
    (1_usize..=3, 0_usize..=8)
        .prop_flat_map(|(triggers, transforms)| {
            let reads: Vec<_> = (0..transforms)
                .map(|index| vec(any::<bool>(), triggers + index))
                .collect();
            (
                Just(triggers),
                reads,
                vec(0..JOINS.len(), transforms),
                vec(values(), transforms),
                Just((0..triggers + transforms).collect::<Vec<_>>()).prop_shuffle(),
                proptest::option::of(values()),
            )
        })
        .prop_map(|(triggers, reads, joins, values, order, output)| {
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
            let mut edges = Vec::new();
            for (index, ((read, join), value)) in reads.iter().zip(&joins).zip(values).enumerate() {
                let me = triggers + index;
                let from: Vec<usize> = read
                    .iter()
                    .enumerate()
                    .filter(|(_, reads)| **reads)
                    .map(|(from, _)| from)
                    .collect();
                edges.extend(
                    from.iter()
                        .map(|from| json!({"from": id(*from), "to": id(me)})),
                );
                let mut node =
                    json!({"id": id(me), "kind": "transform@1", "with": {"value": value}});
                if from.len() > 1 {
                    node["join"] = json!(JOINS[*join]);
                }
                nodes.push(node);
            }
            let count = nodes.len();
            let nodes: Vec<Value> = order.iter().map(|index| nodes[*index].clone()).collect();
            let mut document =
                json!({"kinegraph": 1, "name": "generated", "nodes": nodes, "edges": edges});
            if let Some(output) = output {
                document["output"] = output;
            }
            (document, triggers, count)
        })
}

/// Returns occurrences that may arrive after a start: another start of the run, a timer that fired and an attempt that settled, each under a key of any text.
fn later() -> impl Strategy<Value = Occurrence> {
    prop_oneof![
        values().prop_map(|event| started("t0", event)),
        "(?s).{0,6}".prop_map(|key| Occurrence::TimerFired { key: TimerKey(key) }),
        ("(?s).{0,6}", values()).prop_map(|(key, result)| Occurrence::AttemptSettled {
            key: AttemptKey(key),
            settlement: Settlement::Result(result)
        }),
    ]
}

/// Returns generated cases whose documents the check takes: the run starts from one of its triggers with an event of any form, and up to four later occurrences arrive.
fn cases() -> impl Strategy<Value = Case> {
    (documents(), any::<usize>(), values(), vec(later(), 0..5)).prop_filter_map(
        "a document that the check takes",
        |((document, triggers, nodes), pick, event, later)| {
            let graph = check::check(
                &check::parse(&document.to_string(), None).ok()?,
                &check::LockFile::empty(),
            )
            .ok()?;
            let mut occurrences = vec![started(&format!("t{}", pick % triggers), event)];
            occurrences.extend(later);
            Some(Case {
                graph,
                occurrences,
                nodes,
            })
        },
    )
}

/// Returns the steps that `occurrences` make, each of the state that the one before it gave, from no state, with the state before each.
fn steps(
    graph: &Graph,
    occurrences: &[Occurrence],
    from: Option<State>,
) -> Vec<(Option<State>, Step)> {
    let mut state = from;
    let mut steps = Vec::new();
    for occurrence in occurrences {
        let made = step(graph, state.as_ref(), occurrence).unwrap();
        steps.push((state.clone(), made.clone()));
        state = Some(made.state);
    }
    steps
}

/// Returns the status that an ending gives.
const fn status(ended: &Ended) -> Status {
    match ended {
        Ended::Completed { output: _ } => Status::Completed,
        Ended::Failed { error: _ } => Status::Failed,
        Ended::Cancelled => Status::Cancelled,
    }
}

/// Law L1: the same graph, state, occurrence and instant always give the same step.
///
/// Scenario: 256 generated cases; each occurrence is applied twice to the state that the steps before it gave.
///
/// Expected behavior:
/// - the two steps are the same state and the same commands;
/// - each is written as the same JSON text, member for member in the same order, since a value's equality does not see the order of an object's members.
#[test]
fn the_same_arguments_give_the_same_step() {
    TestRunner::default()
        .run(&cases(), |case| {
            for ((before, made), occurrence) in steps(&case.graph, &case.occurrences, None)
                .iter()
                .zip(&case.occurrences)
            {
                let again = step(&case.graph, before.as_ref(), occurrence).ok();
                prop_assert_eq!(again.as_ref(), Some(made));
                let written =
                    |step: &Step| serde_json::to_string(&(&step.state, &step.commands)).ok();
                prop_assert_eq!(again.as_ref().and_then(written), written(made));
            }
            Ok(())
        })
        .unwrap();
}

/// Law L2: applying a run's occurrences from the start gives its state, and so does a snapshot, written and read back, with the occurrences that came after it.
///
/// Scenario: 256 generated cases; the occurrences are applied from the start, and again from each step's state written as JSON and read back, with the occurrences after that step.
///
/// Expected behavior:
/// - a state written and read back is the same state, and is written again as the same text;
/// - each replay ends in the state that the occurrences applied from the start end in.
#[test]
fn applying_the_occurrences_again_gives_the_state() {
    TestRunner::default()
        .run(&cases(), |case| {
            let live = steps(&case.graph, &case.occurrences, None);
            let last = live.last().map(|(_, step)| step.state.clone());
            prop_assert_eq!(
                &steps(&case.graph, &case.occurrences, None)
                    .last()
                    .map(|(_, step)| step.state.clone()),
                &last
            );
            for (index, (_, made)) in live.iter().enumerate() {
                let snapshot: State =
                    serde_json::from_value(serde_json::to_value(&made.state).unwrap()).unwrap();
                prop_assert_eq!(&snapshot, &made.state);
                prop_assert_eq!(
                    serde_json::to_string(&snapshot).ok(),
                    serde_json::to_string(&made.state).ok()
                );
                let rest = case.occurrences.get(index + 1..).unwrap_or_default();
                let replayed = steps(&case.graph, rest, Some(snapshot.clone()))
                    .last()
                    .map_or(snapshot, |(_, step)| step.state.clone());
                prop_assert_eq!(Some(replayed), last.clone());
            }
            Ok(())
        })
        .unwrap();
}

/// Law L3: the log of tokens only grows, and no firing's phase moves back.
///
/// Scenario: 256 generated cases; each step's state is compared with the state before it.
///
/// Expected behavior:
/// - the log before a step is the start of the log after it;
/// - each firing before a step is in the state after it, at its phase before or at one that `move_phase` allows from it.
#[test]
fn the_log_only_grows_and_no_phase_moves_back() {
    TestRunner::default()
        .run(&cases(), |case| {
            for (before, made) in steps(&case.graph, &case.occurrences, None) {
                let Some(before) = before else { continue };
                prop_assert!(made.state.tokens.starts_with(&before.tokens));
                for (firing, reached) in &before.firings {
                    let after = made.state.firings.get(firing).map(runs::Reached::phase);
                    prop_assert!(
                        after.is_some_and(|after| after == reached.phase()
                            || move_phase(reached.phase(), after).is_ok()),
                        "{firing:?}"
                    );
                }
            }
            Ok(())
        })
        .unwrap();
}

/// Law L4: an occurrence whose id was taken changes nothing, and so does any occurrence for a run that has ended.
///
/// Scenario: 256 generated cases; every occurrence after the start, among them starts of the same run with other events, is applied to the state that the steps before it gave.
///
/// Expected behavior:
/// - each gives the state that it was applied to, and asks for no command.
#[test]
fn a_duplicate_changes_nothing() {
    TestRunner::default()
        .run(&cases(), |case| {
            for (before, made) in steps(&case.graph, &case.occurrences, None)
                .into_iter()
                .skip(1)
            {
                prop_assert_eq!(Some(&made.state), before.as_ref());
                prop_assert!(made.commands.is_empty());
            }
            Ok(())
        })
        .unwrap();
}

/// Law L10: in a run that completed, every firing has settled.
///
/// Scenario: 256 generated cases; the state of the step that starts each run.
///
/// Expected behavior:
/// - the run has completed, in the step that starts it, since every node is a trigger or a literal transform;
/// - every firing has settled.
#[test]
fn a_completed_run_has_every_firing_settled() {
    TestRunner::default()
        .run(&cases(), |case| {
            let (_, first) = &steps(&case.graph, &case.occurrences[..1], None)[0];
            prop_assert_eq!(first.state.status, Status::Completed);
            prop_assert_eq!(first.state.firings.len(), case.nodes);
            prop_assert!(
                first
                    .state
                    .firings
                    .values()
                    .all(|reached| reached.phase().is_settled())
            );
            Ok(())
        })
        .unwrap();
}

/// Law L11: the status that a step stores is the one that the foundations' list gives of the state, worked out again by the one function that the step uses.
///
/// Scenario: 256 generated cases; the step that starts each run, whose run ends in it.
///
/// Expected behavior:
/// - `ending` of the step's state gives the ending that the step's `finish` carries, under the key of the run's end;
/// - the status that the state stores is that ending's.
///
/// Every generated run completes, and a completed run's end settles nothing, so the state after the step is the state that the step decided its ending from. A run that ends otherwise comes with what makes it fail.
#[test]
fn the_status_worked_out_again_is_the_one_stored() {
    TestRunner::default()
        .run(&cases(), |case| {
            let (_, first) = &steps(&case.graph, &case.occurrences[..1], None)[0];
            let ended = ending(&case.graph, &first.state).unwrap();
            prop_assert_eq!(first.state.status, status(&ended));
            let key = kinegraph_machine::finish_key(&RunId("r1".to_owned()));
            prop_assert_eq!(&first.commands, &vec![Command::Finish { key, ended }]);
            Ok(())
        })
        .unwrap();
}
