// SPDX-License-Identifier: Apache-2.0
//! The laws that a step starts to hold (foundations §4: L1 to L4 and L9 to L11), over generated documents of triggers, literal transforms and waits of literal durations, each checked into its graph, and over sequences of occurrences that start a run and then arrive for it, its waits' timers among them.

use std::num::NonZeroU32;

use check::Graph;
use graphs::Name;
use json_strategies::values;
use kinegraph_machine::{Step, ending, move_phase, root_tag, timer_key};
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::test_runner::TestRunner;
use proptest::{prop_assert, prop_assert_eq, prop_assert_ne};
use runs::{
    AttemptKey, Command, Ended, Instant, Occurrence, RunId, Settlement, State, Status, TimerKey,
    TimerName,
};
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
struct Case {
    graph: Graph,
    occurrences: Vec<(Occurrence, Instant)>,
    nodes: usize,
}

/// A generated document: the document, its count of triggers and of nodes, and the ids of its waits in the order in which they were made.
type Document = (Value, usize, usize, Vec<String>);

/// Returns documents of one to three triggers and up to eight nodes after them, each a transform whose value is a literal of any form or a wait of a literal `duration_seconds`, each after any of the nodes before it in an order that has no cycle, with a join where it has more than one in-edge, the nodes written in any order, and an output that is a literal or left out.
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
                vec(values(), after),
                Just((0..triggers + after).collect::<Vec<_>>()).prop_shuffle(),
                proptest::option::of(values()),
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
                let mut node = match wait {
                    Some(seconds) => {
                        wait_ids.push(id(me));
                        json!({"id": id(me), "kind": "wait@1", "with": {"duration_seconds": seconds}})
                    }
                    None => json!({"id": id(me), "kind": "transform@1", "with": {"value": value}}),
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
            if let Some(output) = output {
                document["output"] = output;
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
fn cases() -> impl Strategy<Value = Case> {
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
                    at = at.later_by(3_600);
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
fn steps(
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
            for ((before, made), (occurrence, at)) in steps(&case.graph, &case.occurrences, None)
                .iter()
                .zip(&case.occurrences)
            {
                let again = step_at(&case.graph, before.as_ref(), occurrence, *at).ok();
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

/// Law L4: an occurrence whose id was taken changes nothing, and so does one that names nothing open in the run, and any occurrence for a run that has ended.
///
/// Scenario: 256 generated cases; every occurrence after the start, among them starts of the same run with other events, timers of any key, the timers of its waits more than once, and attempts that settled, is applied to the state that the steps before it gave.
///
/// Expected behavior:
/// - each but the `timer_fired` of a timer that the state holds open gives the state that it was applied to, and asks for no command.
#[test]
fn a_duplicate_changes_nothing() {
    TestRunner::default()
        .run(&cases(), |case| {
            let made = steps(&case.graph, &case.occurrences, None);
            for ((before, made), (occurrence, _)) in made.iter().zip(&case.occurrences).skip(1) {
                if let Occurrence::TimerFired { key } = occurrence
                    && before
                        .as_ref()
                        .is_some_and(|state| state.timers.contains_key(key))
                {
                    continue;
                }
                prop_assert_eq!(Some(&made.state), before.as_ref());
                prop_assert!(made.commands.is_empty());
            }
            Ok(())
        })
        .unwrap();
}

/// Law L9: a run that is not final has something open that its state names; of the six kinds, this build opens timers alone, and each timer that is open is one that can still fire.
///
/// Scenario: 256 generated cases; the state after each step.
///
/// Expected behavior:
/// - each state whose run is running holds a timer open, and no job;
/// - in every state, each open timer's firing is running, so a timer that is open can fire and end its wait. No step of this build settles a firing from outside its timer; a step that does must close that firing's timers in the same step.
#[test]
fn a_run_that_is_not_final_has_a_timer_open() {
    TestRunner::default()
        .run(&cases(), |case| {
            for (_, made) in steps(&case.graph, &case.occurrences, None) {
                if made.state.status == Status::Running {
                    prop_assert!(!made.state.timers.is_empty());
                    prop_assert!(made.state.jobs.is_empty());
                }
                for timer in made.state.timers.values() {
                    prop_assert_eq!(
                        made.state.firings.get(&timer.firing),
                        Some(&runs::Reached::Running)
                    );
                }
            }
            Ok(())
        })
        .unwrap();
}

/// Law L10: in a run that completed, every firing has settled.
///
/// Scenario: 256 generated cases; the state after each step, and after the last, once every wait's timer has fired.
///
/// Expected behavior:
/// - after the last step the run has completed, with a firing for each node, since every node is a trigger, a literal transform or a wait whose timer fired;
/// - in each state whose run has completed, every firing has settled.
#[test]
fn a_completed_run_has_every_firing_settled() {
    TestRunner::default()
        .run(&cases(), |case| {
            let made = steps(&case.graph, &case.occurrences, None);
            let last = &made.last().unwrap().1.state;
            prop_assert_eq!(last.status, Status::Completed);
            prop_assert_eq!(last.firings.len(), case.nodes);
            for (_, made) in &made {
                if made.state.status == Status::Completed {
                    prop_assert!(
                        made.state
                            .firings
                            .values()
                            .all(|reached| reached.phase().is_settled())
                    );
                }
            }
            Ok(())
        })
        .unwrap();
}

/// Law L11: the status that a step stores is the one that the foundations' list gives of the state, worked out again by the one function that the step uses.
///
/// Scenario: 256 generated cases; each step.
///
/// Expected behavior:
/// - a step that asks `finish` asks it once, last, under the key of the run's end, with the ending that `ending` gives of the step's state, and the status that the state stores is that ending's;
/// - a step whose run is still running has no ending: a timer is open.
///
/// Every generated run completes, and a completed run's end settles nothing, so the state after the step is the state that the step decided its ending from. A run that ends otherwise comes with what makes it fail.
#[test]
fn the_status_worked_out_again_is_the_one_stored() {
    TestRunner::default()
        .run(&cases(), |case| {
            let key = kinegraph_machine::finish_key(&RunId("r1".to_owned()));
            for (_, made) in steps(&case.graph, &case.occurrences, None) {
                let finishes: Vec<&Command> = (made.commands.iter())
                    .filter(|command| matches!(command, Command::Finish { key: _, ended: _ }))
                    .collect();
                match ending(&case.graph, &made.state) {
                    Some(ended) if !finishes.is_empty() => {
                        prop_assert_eq!(made.state.status, status(&ended));
                        let finish = Command::Finish {
                            key: key.clone(),
                            ended,
                        };
                        prop_assert_eq!(finishes, vec![&finish]);
                        prop_assert_eq!(made.commands.last(), Some(&finish));
                    }
                    Some(_) => prop_assert_ne!(made.state.status, Status::Running),
                    None => {
                        prop_assert_eq!(made.state.status, Status::Running);
                        prop_assert!(finishes.is_empty());
                    }
                }
            }
            Ok(())
        })
        .unwrap();
}
