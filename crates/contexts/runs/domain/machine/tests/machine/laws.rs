// SPDX-License-Identifier: Apache-2.0
//! The laws that a step starts to hold (foundations §4: L1 to L4 and L9 to L11), over the generated cases of [`cases`]; L5 is in [`emissions`], and L12, with L4 of messages, in [`messages`]. Beside them, in [`left_ready`], that a step leaves nothing that could fire (foundations, statement 6).

pub(crate) mod cases;
mod emissions;
mod left_ready;
mod messages;

use std::time::Duration;

use kinegraph_machine::{Step, attempt_key, ending, move_phase};
use proptest::test_runner::{Config as ProptestConfig, TestRunner};
use proptest::{prop_assert, prop_assert_eq, prop_assert_ne};
use runs::{Command, Ended, Instant, Occurrence, RunId, Started, State, Status, Taken};

use crate::step_at;
use cases::{cases, steps};

/// Returns the status that `ended` writes, as runs' formats write it under its member `status`: the word that a state writes of the status that the ending gives.
fn written(ended: &Ended) -> serde_json::Value {
    serde_json::to_value(ended).unwrap()["status"].take()
}

/// Law L1: the same graph, state, occurrence and instant always give the same step.
///
/// Scenario: 256 generated cases; each occurrence is applied twice to the state that the steps before it gave.
///
/// Expected behavior:
/// - the two steps are the same state and the same commands, and make the same of a message;
/// - each is written as the same JSON text, member for member in the same order, since a value's equality does not see the order of an object's members.
#[test]
fn the_same_arguments_give_the_same_step() {
    TestRunner::default()
        .run(&cases(), |case| {
            for ((before, stepped), (occurrence, at)) in steps(&case.graph, &case.occurrences, None)
                .iter()
                .zip(&case.occurrences)
            {
                let again = step_at(&case.graph, before.as_ref(), occurrence, *at).ok();
                prop_assert_eq!(again.as_ref(), Some(stepped));
                let written = |step: &Step| {
                    serde_json::to_string(&(&step.state, &step.commands, &step.message)).ok()
                };
                prop_assert_eq!(again.as_ref().and_then(written), written(stepped));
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
            for (index, (_, stepped)) in live.iter().enumerate() {
                let snapshot: State =
                    serde_json::from_value(serde_json::to_value(&stepped.state).unwrap()).unwrap();
                prop_assert_eq!(&snapshot, &stepped.state);
                prop_assert_eq!(
                    serde_json::to_string(&snapshot).ok(),
                    serde_json::to_string(&stepped.state).ok()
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
            for (before, stepped) in steps(&case.graph, &case.occurrences, None) {
                let Some(before) = before else { continue };
                prop_assert!(stepped.state.tokens.starts_with(&before.tokens));
                for (firing, reached) in &before.firings {
                    let after = stepped.state.firings.get(firing).map(runs::Reached::phase);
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

/// Law L4: every occurrence but a message changes nothing where its id was taken, where it names nothing open in the run, and where the run has ended.
///
/// Scenario: 256 generated cases; every occurrence after the start, among them starts of the same run with other events, timers and attempts of any key, the timers of its waits more than once, the settlements of its attempts more than once, and emissions of its mounted processes whose ids repeat, is applied to the state that the steps before it gave.
///
/// Expected behavior:
/// - each but a message, of which [`messages`] says what it adds, the `timer_fired` of a timer that the state holds open, the `attempt_settled` of the newest attempt of a job that it holds open, and an `emitted` of the firing of such a job whose id was not taken, gives the state that it was applied to, and asks for no command.
#[test]
fn a_duplicate_changes_nothing() {
    TestRunner::default()
        .run(&cases(), |case| {
            let all = steps(&case.graph, &case.occurrences, None);
            for ((before, stepped), (occurrence, _)) in all.iter().zip(&case.occurrences).skip(1) {
                let open = before.as_ref().is_some_and(|state| match occurrence {
                    Occurrence::TimerFired { key } => state.timers.contains_key(key),
                    Occurrence::AttemptSettled { key, settlement: _ } => (state.jobs.iter())
                        .any(|(job, open)| attempt_key(job, open.attempt) == *key),
                    Occurrence::Emitted(emitted) => {
                        let id = emitted.id.clone();
                        !state.taken.contains(&Taken::Arrival { id })
                            && (state.jobs.values()).any(|job| job.firing == emitted.firing)
                    }
                    Occurrence::Message(_) => true,
                    Occurrence::Started(Started {
                        run: _,
                        trigger: _,
                        event: _,
                        input: _,
                        space: _,
                    }) => false,
                });
                if open {
                    continue;
                }
                prop_assert_eq!(Some(&stepped.state), before.as_ref());
                prop_assert!(stepped.commands.is_empty());
            }
            Ok(())
        })
        .unwrap();
}

/// Law L9: a run that is not final has something open that its state names; of the six kinds, this build opens timers and jobs alone, and each that is open is one that can still end its firing.
///
/// Scenario: 256 generated cases; the state after each step.
///
/// Expected behavior:
/// - each state whose run is running holds a timer or a job open;
/// - in every state, each open timer's and each open job's firing is running, so a timer that is open can fire and end its wait, and an attempt of a job that is open can settle and end its firing. A firing that waits settles only as its timer fires, its job's attempt settles or its work closes it, and a step that settles it closes its timer or its job in the same step.
#[test]
fn a_run_that_is_not_final_has_a_timer_or_a_job_open() {
    TestRunner::default()
        .run(&cases(), |case| {
            for (_, stepped) in steps(&case.graph, &case.occurrences, None) {
                if stepped.state.status == Status::Running {
                    prop_assert!(
                        !(stepped.state.timers.is_empty() && stepped.state.jobs.is_empty())
                    );
                }
                let firings = (stepped.state.timers.values().map(|timer| &timer.firing))
                    .chain(stepped.state.jobs.values().map(|job| &job.firing));
                for firing in firings {
                    prop_assert_eq!(
                        stepped.state.firings.get(firing),
                        Some(&runs::Reached::Running)
                    );
                }
            }
            Ok(())
        })
        .unwrap();
}

/// Adds to `seen` what `step`, made at `at`, of the run of `graph`, came to: each run's end by its status, or as `the run failed with` and its error's type; each firing's failure as `a firing failed with` and its error's type; `another attempt` where it asks for an attempt after the first, `a named wait` where that attempt waits longer than any wait that a generated node's `retry` gives, and, of a switch that succeeded, its mode, whether it states a default port, `a port made active` and `a port left inactive` where a port of its cases or its default, each of which an edge leaves, was not made active.
fn tally(
    step: &Step,
    graph: &check::Graph,
    at: Instant,
    seen: &mut std::collections::BTreeSet<String>,
) {
    for command in &step.commands {
        match command {
            Command::Finish { key: _, ended } => {
                seen.insert(match ended {
                    Ended::Failed { error } => {
                        format!("the run failed with {}", error.error_type.0)
                    }
                    Ended::Completed { output: _ } | Ended::Cancelled => {
                        written(ended).as_str().unwrap().to_owned()
                    }
                });
            }
            Command::Run(attempt) if attempt.attempt.get() > 1 => {
                seen.insert("another attempt".to_owned());
                if attempt.not_before > at.later_by(Duration::from_mins(1)) {
                    seen.insert("a named wait".to_owned());
                }
            }
            Command::Run(_) | Command::Cancel { key: _ } | Command::SetTimer { key: _, at: _ } => {}
        }
    }
    for (firing, reached) in &step.state.firings {
        let node = graph.node(&firing.node);
        let choice = match node.map(check::Node::shape) {
            Some(check::Shape::Choice(choice)) => Some(choice),
            Some(
                check::Shape::Trigger(_)
                | check::Shape::Transform(_)
                | check::Shape::Wait(_)
                | check::Shape::Effect(_)
                | check::Shape::Mounted(_)
                | check::Shape::Receive(_),
            )
            | None => None,
        };
        match reached {
            runs::Reached::Failed { error } => {
                seen.insert(format!("a firing failed with {}", error.error_type.0));
                if choice.is_some() {
                    seen.insert("a switch failed".to_owned());
                }
            }
            runs::Reached::Succeeded { ports: active } => {
                if let Some(choice) = choice {
                    seen.insert(format!("a switch under {:?}", choice.mode()));
                    seen.insert(
                        if choice.default_port().is_some() {
                            "a default port"
                        } else {
                            "no default port"
                        }
                        .to_owned(),
                    );
                    seen.insert(
                        if active.is_empty() {
                            "no port active"
                        } else {
                            "a port made active"
                        }
                        .to_owned(),
                    );
                    let mut ports =
                        (choice.cases().iter().map(check::Case::port)).chain(choice.default_port());
                    if ports.any(|port| !active.contains(port)) {
                        seen.insert("a port left inactive".to_owned());
                    }
                }
            }
            runs::Reached::Pending
            | runs::Reached::Running
            | runs::Reached::Skipped
            | runs::Reached::UpstreamFailed
            | runs::Reached::Cancelled => {}
        }
    }
}

/// Adds to `seen` what `step` of the run of `graph` came to of its mounted processes: `closed on` and the port of each that closed, `closed on failed with` and the type of the error of each that closed so, and `a job told to stop` where it asks `cancel`.
fn tally_closings(
    step: &Step,
    graph: &check::Graph,
    seen: &mut std::collections::BTreeSet<String>,
) {
    for token in &step.state.tokens {
        let node = graph.node(&token.node);
        if let Some(check::Shape::Mounted(_)) = node.map(check::Node::shape) {
            seen.insert(format!("closed on {}", token.port.0));
            if token.port.0 == "failed" {
                let error_type = token.payload["type"].as_str().unwrap();
                seen.insert(format!("closed on failed with {error_type}"));
            }
        }
    }
    if (step.commands.iter()).any(|command| matches!(command, Command::Cancel { key: _ })) {
        seen.insert("a job told to stop".to_owned());
    }
}

/// Law L10: in a run that completed, every firing has settled.
///
/// Scenario: 1,024 generated cases; the state after each step, and after the last, once every wait's timer has fired, every effect's attempts have settled and every mounted process has closed.
///
/// Expected behavior:
/// - after the last step the run has ended, with a firing for each node of the root region and one for each node of a receive's region under the tag of each message that the receive admitted, since every node is a trigger, a transform, a switch, a wait whose timer fired or that settled without one, an effect whose attempt settled or that settled without one, or a mounted process that closed or that settled without work; it has completed, or failed with a failure that nothing answered or an output that could not be worked out, and never stalled;
/// - in each state whose run has completed, every firing has settled;
/// - over the cases, switches succeeded under each mode, with a default port and with none, one made a port active, one left a port of its own inactive and one made none active, and a switch failed; firings failed with `expression.failed`, `config.violated`, `result.violated`, `failure.violated` and a failure of the kind's own and `attempt.crashed`, a library's, after the last attempt, another attempt was asked for, once after a wait that the failure named; mounted processes closed on each port of their kind and on `failed`, with `emission.violated` and `closing.missing` among their errors, and a job was told to stop; and runs completed, failed with `run.unanswered_failure` and failed with `run.no_output`.
#[test]
fn a_completed_run_has_every_firing_settled() {
    let seen = std::cell::RefCell::new(std::collections::BTreeSet::new());
    // The tally needs outcomes that only some cases reach, so this law runs over four times the cases of the others.
    TestRunner::new(ProptestConfig::with_cases(1_024))
        .run(&cases(), |case| {
            let all = steps(&case.graph, &case.occurrences, None);
            let mut seen = seen.borrow_mut();
            for ((_, step), (_, at)) in all.iter().zip(&case.occurrences) {
                tally(step, &case.graph, *at, &mut seen);
                tally_closings(step, &case.graph, &mut seen);
            }
            let last = &all.last().unwrap().1.state;
            prop_assert_ne!(last.status, Status::Running);
            prop_assert!(
                last.firings
                    .values()
                    .all(|reached| reached.phase().is_settled())
            );
            prop_assert_eq!(last.firings.len(), case.regions.firings(last).len());
            for (_, stepped) in &all {
                if stepped.state.status == Status::Completed {
                    prop_assert!(
                        stepped
                            .state
                            .firings
                            .values()
                            .all(|reached| reached.phase().is_settled())
                    );
                }
            }
            Ok(())
        })
        .unwrap();
    assert!(
        !seen.borrow().contains("the run failed with run.stalled"),
        "a generated run stalled"
    );
    for outcome in [
        "completed",
        "the run failed with run.unanswered_failure",
        "the run failed with run.no_output",
        "a firing failed with expression.failed",
        "a firing failed with config.violated",
        "a firing failed with result.violated",
        "a firing failed with failure.violated",
        "a firing failed with shop.busy",
        "a firing failed with attempt.crashed",
        "another attempt",
        "a named wait",
        "a switch under FirstMatch",
        "a switch under AllMatches",
        "a default port",
        "no default port",
        "a port made active",
        "a port left inactive",
        "no port active",
        "a switch failed",
        "closed on done",
        "closed on left",
        "closed on failed",
        "closed on failed with emission.violated",
        "closed on failed with closing.missing",
        "a job told to stop",
    ] {
        assert!(seen.borrow().contains(outcome), "{outcome}");
    }
}

/// Law L11: the status that a step stores is the one that the foundations' list gives of the state, worked out again by the one function that the step uses.
///
/// Scenario: 256 generated cases; each step.
///
/// Expected behavior:
/// - a step that asks `finish` asks it once, last, under the key of the run's end, with the ending that `ending` gives of the step's state, and the status that the state stores is that ending's;
/// - a step whose run is still running has no ending: a timer or a job is open.
///
/// Every generated run ends quiet with every firing settled, whether it completes or fails, so its end settles nothing, and the state after the step is the state that the step decided its ending from.
#[test]
fn the_status_worked_out_again_is_the_one_stored() {
    TestRunner::default()
        .run(&cases(), |case| {
            let key = kinegraph_machine::finish_key(&RunId("r1".to_owned()));
            for (_, stepped) in steps(&case.graph, &case.occurrences, None) {
                let finishes: Vec<&Command> = (stepped.commands.iter())
                    .filter(|command| matches!(command, Command::Finish { key: _, ended: _ }))
                    .collect();
                match ending(&case.graph, &stepped.state) {
                    Some(ended) if !finishes.is_empty() => {
                        prop_assert_eq!(
                            serde_json::to_value(stepped.state.status).unwrap(),
                            written(&ended)
                        );
                        let finish = Command::Finish {
                            key: key.clone(),
                            ended,
                        };
                        prop_assert_eq!(finishes, vec![&finish]);
                        prop_assert_eq!(stepped.commands.last(), Some(&finish));
                    }
                    Some(_) => prop_assert_ne!(stepped.state.status, Status::Running),
                    None => {
                        prop_assert_eq!(stepped.state.status, Status::Running);
                        prop_assert!(finishes.is_empty());
                    }
                }
            }
            Ok(())
        })
        .unwrap();
}
