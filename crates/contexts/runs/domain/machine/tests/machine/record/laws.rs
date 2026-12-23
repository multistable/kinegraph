// SPDX-License-Identifier: Apache-2.0
//! What every record of a generated run holds (record §1, §2, §7, §8), over the generated cases of the machine's laws, each run's record worked out after each of its steps from the record before it.

use super::Definitions;
use crate::laws::cases::{Case, cases, steps};
use graphs::{Name, WorkflowName};
use kinegraph_machine::{Seen, Step, record_after};
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use runs::record::{Firing, Open, Phase, Record, Status};
use runs::{Instant, Occurrence, State, Tag};
use serde_json::{Value, json};

/// One write of a generated run's record: the occurrence and its instant, the state before the step and the step, and the record before it and after it.
struct Write<'c> {
    occurrence: &'c Occurrence,
    at: Instant,
    state: Option<State>,
    step: Step,
    before: Option<Record>,
    after: Record,
}

/// Returns what the runner saw of every generated run: the workflow `graph`, with no key, no principal and no label, and every job that the run ever opens handed out.
fn seen(case: &Case) -> Seen {
    let handed_out = (steps(&case.graph, &case.occurrences, None).into_iter())
        .flat_map(|(_, step)| step.state.jobs.into_keys())
        .collect();
    Seen {
        workflow: WorkflowName::written("graph").unwrap(),
        key: None,
        started_by: None,
        labels: runs::Labels::default(),
        handed_out,
    }
}

/// Returns each write of the record of `case`'s run, after each of its steps, worked out from the record before it.
fn writes(case: &Case) -> Vec<Write<'_>> {
    let seen = seen(case);
    let mut before: Option<Record> = None;
    let mut writes = Vec::new();
    for ((state, step), (occurrence, at)) in steps(&case.graph, &case.occurrences, None)
        .into_iter()
        .zip(&case.occurrences)
    {
        let after = record_after(before.as_ref(), &case.graph, occurrence, *at, &step, &seen);
        writes.push(Write {
            occurrence,
            at: *at,
            state,
            step,
            before: before.replace(after.clone()),
            after,
        });
    }
    writes
}

/// Returns the phase that a record holds, without what it holds.
const fn phase(phase: &Phase) -> runs::Phase {
    match phase {
        Phase::Pending => runs::Phase::Pending,
        Phase::Running { started_at: _ } => runs::Phase::Running,
        Phase::Succeeded {
            ports: _,
            started_at: _,
            ended_at: _,
        } => runs::Phase::Succeeded,
        Phase::Failed {
            error: _,
            started_at: _,
            ended_at: _,
        } => runs::Phase::Failed,
        Phase::Skipped => runs::Phase::Skipped,
        Phase::UpstreamFailed => runs::Phase::UpstreamFailed,
        Phase::Cancelled {
            started_at: _,
            ended_at: _,
        } => runs::Phase::Cancelled,
    }
}

/// Returns the status that a record holds, without what it holds, as a state holds it; none for `pending`, which no state holds (machine §1).
const fn status(status: &Status) -> Option<runs::Status> {
    match status {
        Status::Pending => None,
        Status::Running => Some(runs::Status::Running),
        Status::Completed {
            output: _,
            ended_at: _,
        } => Some(runs::Status::Completed),
        Status::Failed {
            error: _,
            ended_at: _,
        } => Some(runs::Status::Failed),
        Status::Cancelled { ended_at: _ } => Some(runs::Status::Cancelled),
    }
}

/// Returns the instant at which a firing that a record holds started, where it has.
const fn started_at(phase: &Phase) -> Option<Instant> {
    match phase {
        Phase::Running { started_at }
        | Phase::Succeeded {
            ports: _,
            started_at,
            ended_at: _,
        }
        | Phase::Failed {
            error: _,
            started_at,
            ended_at: _,
        } => Some(*started_at),
        Phase::Cancelled {
            started_at,
            ended_at: _,
        } => *started_at,
        Phase::Pending | Phase::Skipped | Phase::UpstreamFailed => None,
    }
}

/// Returns the firing of `firings` whose node and tag are `node` and `tag`.
fn find<'f>(firings: &'f [Firing], node: &Name, tag: &Tag) -> Option<&'f Firing> {
    (firings.iter()).find(|firing| firing.node == *node && firing.tag == *tag)
}

/// A firing, without its work and its instants: its node, its tag, its phase, and its ports where it succeeded or its error where it failed.
type Settled<'a> = (&'a Name, &'a Tag, runs::Phase, Value);

/// Returns each firing that `record` holds, without its work and its instants.
fn written_firings(record: &Record) -> Vec<Settled<'_>> {
    (record.firings.iter())
        .map(|firing| {
            let held = match &firing.phase {
                Phase::Succeeded {
                    ports,
                    started_at: _,
                    ended_at: _,
                } => json!(ports),
                Phase::Failed {
                    error,
                    started_at: _,
                    ended_at: _,
                } => json!(error),
                Phase::Pending
                | Phase::Running { started_at: _ }
                | Phase::Cancelled {
                    started_at: _,
                    ended_at: _,
                }
                | Phase::Skipped
                | Phase::UpstreamFailed => Value::Null,
            };
            (&firing.node, &firing.tag, phase(&firing.phase), held)
        })
        .collect()
}

/// Returns each firing that `state` holds, without what the record adds.
fn state_firings(state: &State) -> Vec<Settled<'_>> {
    (state.firings.iter())
        .map(|(firing, reached)| {
            let held = match reached {
                runs::Reached::Succeeded { ports } => json!(ports),
                runs::Reached::Failed { error } => json!(error),
                runs::Reached::Pending
                | runs::Reached::Running
                | runs::Reached::Skipped
                | runs::Reached::UpstreamFailed
                | runs::Reached::Cancelled => Value::Null,
            };
            (&firing.node, &firing.tag, reached.phase(), held)
        })
        .collect()
}

/// The same record, the same step and the same runner's sight give the same record, and a replay of a run's occurrences from its start gives the records that its steps gave (the record's side of laws 1 and 2).
///
/// Scenario: 256 generated cases; each record is worked out again from the record before it and the same step, and the run's occurrences are applied again from the start, each record worked out after its step.
///
/// Expected behavior:
/// - each record worked out again is the same record;
/// - the replay gives the same records, in the same order.
#[test]
fn a_record_worked_out_again_from_the_same_step_is_the_same_record() {
    TestRunner::default()
        .run(&cases(), |case| {
            let seen = seen(&case);
            let live = writes(&case);
            for write in &live {
                let again = record_after(
                    write.before.as_ref(),
                    &case.graph,
                    write.occurrence,
                    write.at,
                    &write.step,
                    &seen,
                );
                prop_assert_eq!(&again, &write.after);
            }
            let replayed: Vec<Record> =
                writes(&case).into_iter().map(|write| write.after).collect();
            let live: Vec<Record> = live.into_iter().map(|write| write.after).collect();
            prop_assert_eq!(replayed, live);
            Ok(())
        })
        .unwrap();
}

/// After each step, a record holds what the state holds: the run's own fields, its status, what it waits for, every firing at its phase with its ports or its error, and every token in its order (record §2, R2).
///
/// Scenario: 256 generated cases; each record is compared with the state of the step after which it was worked out.
///
/// Expected behavior:
/// - the run's id, revision, edition, trigger, input and start are the state's, and its status is the state's;
/// - what it waits for is the state's jobs, by their keys, and then its timers, by theirs;
/// - its firings are the state's, in the same order, each at the phase that the state holds, with the same ports where it succeeded and the same error where it failed;
/// - its tokens are the state's log, in its order: the same node, tag, port and payload.
#[test]
fn a_record_holds_what_the_state_holds_after_each_step() {
    TestRunner::default()
        .run(&cases(), |case| {
            for Write { step, after, .. } in writes(&case) {
                let state = &step.state;
                let run = &after.run;
                prop_assert_eq!(
                    (
                        &run.run,
                        &run.revision,
                        run.edition,
                        &run.trigger,
                        &run.input,
                        run.started_at
                    ),
                    (
                        &state.run,
                        &state.revision,
                        Some(state.edition),
                        &state.trigger,
                        &state.input,
                        state.started_at
                    )
                );
                prop_assert_eq!(status(&run.status), Some(state.status));
                let open: Vec<String> = (run.open.iter())
                    .map(|open| match open {
                        Open::Job {
                            node: _,
                            tag: _,
                            key,
                            kind: _,
                            handed_out: _,
                        } => key.0.clone(),
                        Open::Timer {
                            node: _,
                            tag: _,
                            key,
                            name: _,
                            at: _,
                        } => key.0.clone(),
                    })
                    .collect();
                let keys: Vec<String> = (state.jobs.keys().map(|key| key.0.clone()))
                    .chain(state.timers.keys().map(|key| key.0.clone()))
                    .collect();
                prop_assert_eq!(open, keys);
                prop_assert_eq!(written_firings(&after), state_firings(state));
                let tokens: Vec<_> = (after.tokens.iter())
                    .map(|token| (&token.node, &token.tag, &token.port, &token.payload))
                    .collect();
                let log: Vec<_> = (state.tokens.iter())
                    .map(|token| (&token.node, &token.tag, &token.port, &token.payload))
                    .collect();
                prop_assert_eq!(tokens, log);
            }
            Ok(())
        })
        .unwrap();
}

/// A step that changes nothing, as a duplicate does, writes the record before it as it stood, with its number (law 4).
///
/// Scenario: 256 generated cases; each step after the start that gives the state that it was applied to and asks for no command.
///
/// Expected behavior:
/// - the record after it is the record before it.
#[test]
fn a_step_that_changes_nothing_writes_the_record_before_it() {
    TestRunner::default()
        .run(&cases(), |case| {
            for write in writes(&case) {
                if write.state.as_ref() == Some(&write.step.state) && write.step.commands.is_empty()
                {
                    prop_assert_eq!(write.before.as_ref(), Some(&write.after));
                }
            }
            Ok(())
        })
        .unwrap();
}

/// The record's number goes up by one at a write that changes a part, and stays at one that changes none, so it never goes down (R1); the parts at the new number are exactly the parts that the write changed, and every other is as it stood (R3).
///
/// Scenario: 256 generated cases; each record is compared with the record before it.
///
/// Expected behavior:
/// - the first record's number is 1, and every part is at 1;
/// - each other's number is the number before it, where it is the record before it, or one more;
/// - a part at the new number differs from the part that it was, or is new, and a part at an older number is as it stood.
#[test]
fn the_parts_at_a_new_number_are_exactly_those_that_changed() {
    TestRunner::default()
        .run(&cases(), |case| {
            for write in writes(&case) {
                let after = &write.after;
                let number = after.number;
                let Some(before) = &write.before else {
                    prop_assert_eq!(number.get(), 1);
                    prop_assert_eq!(after.run.changed, number);
                    proptest::prop_assert!(
                        after.firings.iter().all(|firing| firing.changed == number)
                    );
                    proptest::prop_assert!(
                        after.tokens.iter().all(|token| token.changed == number)
                    );
                    continue;
                };
                if number == before.number {
                    prop_assert_eq!(after, before);
                    continue;
                }
                prop_assert_eq!(number.get(), before.number.get() + 1);
                let at_number = |changed| changed == number;
                if at_number(after.run.changed) {
                    proptest::prop_assert_ne!(
                        &runs::record::Run {
                            changed: before.run.changed,
                            ..after.run.clone()
                        },
                        &before.run
                    );
                } else {
                    prop_assert_eq!(&after.run, &before.run);
                }
                for firing in &after.firings {
                    let was = find(&before.firings, &firing.node, &firing.tag);
                    if at_number(firing.changed) {
                        let unchanged = was.is_some_and(|was| {
                            Firing {
                                changed: was.changed,
                                ..firing.clone()
                            } == *was
                        });
                        proptest::prop_assert!(!unchanged);
                    } else {
                        prop_assert_eq!(Some(firing), was);
                    }
                }
                for (index, token) in after.tokens.iter().enumerate() {
                    prop_assert_eq!(at_number(token.changed), index >= before.tokens.len());
                }
            }
            Ok(())
        })
        .unwrap();
}

/// What a record wrote of a token, of a firing's start and settling, and of an attempt that ended never changes (law 3, R1).
///
/// Scenario: 256 generated cases; each record is compared with the record before it.
///
/// Expected behavior:
/// - the tokens before are the start of the tokens after, each as it was written;
/// - a firing that had started before started at the same instant after; one that had settled before is at the same phase after, with the same instants;
/// - each attempt before is in the firing after, and one that had ended is as it was written.
#[test]
fn what_a_record_wrote_of_a_token_a_start_or_an_ended_attempt_never_changes() {
    TestRunner::default()
        .run(&cases(), |case| {
            for write in writes(&case) {
                let Some(before) = &write.before else {
                    continue;
                };
                let after = &write.after;
                proptest::prop_assert!(after.tokens.starts_with(&before.tokens));
                for was in &before.firings {
                    let now = find(&after.firings, &was.node, &was.tag);
                    let now = now.map(|firing| (&firing.phase, &firing.work));
                    proptest::prop_assert!(now.is_some());
                    let Some((phase_after, work_after)) = now else {
                        continue;
                    };
                    if let Some(started) = started_at(&was.phase) {
                        prop_assert_eq!(started_at(phase_after), Some(started));
                    }
                    if phase(&was.phase).is_settled() {
                        prop_assert_eq!(phase_after, &was.phase);
                    }
                    let attempts = |work: &Option<runs::record::OutsideWork>| {
                        work.as_ref()
                            .map_or_else(Vec::new, |work| work.attempts.clone())
                    };
                    let (attempts_before, attempts_after) =
                        (attempts(&was.work), attempts(work_after));
                    proptest::prop_assert!(attempts_after.len() >= attempts_before.len());
                    for (was, now) in attempts_before.iter().zip(&attempts_after) {
                        prop_assert_eq!(was.attempt, now.attempt);
                        if was.ended_at.is_some() {
                            prop_assert_eq!(was, now);
                        }
                    }
                }
            }
            Ok(())
        })
        .unwrap();
}

/// Every part of every record passes its definition in the schema of a record's parts that the crate publishes, read alone, by the validator (record §2).
///
/// Scenario: 256 generated cases; the run's own fields, each firing and each token of each record are written as JSON and validated against the definitions `Run`, `Firing` and `Token` of `contracts/schemas/record.v1.json`.
///
/// Expected behavior:
/// - each passes its definition: the validator finds no keyword unmet.
#[test]
fn every_part_passes_its_definition_in_the_published_schema() {
    let definitions = Definitions::published();
    TestRunner::default()
        .run(&cases(), |case| {
            for Write { after, .. } in writes(&case) {
                prop_assert_eq!(definitions.unmet(&after), Vec::new());
            }
            Ok(())
        })
        .unwrap();
}

/// Each part's text that a store keeps reads back, as JSON, as the part written as a value: no part is written as the empty text in place of what it holds (record §7).
///
/// Scenario: 256 generated cases; the texts of the parts of each record are made, and each is read as JSON.
///
/// Expected behavior:
/// - the texts are read back as the run's own fields, then each firing and each token, each written as a JSON value, in the record's order.
#[test]
fn each_part_s_text_reads_back_as_the_part_written_as_a_value() {
    TestRunner::default()
        .run(&cases(), |case| {
            for Write { after, .. } in writes(&case) {
                let read: Vec<Option<Value>> = (after.parts().iter())
                    .map(|part| serde_json::from_str(&part.text).ok())
                    .collect();
                let mut written = vec![serde_json::to_value(&after.run).ok()];
                written.extend(
                    (after.firings.iter()).map(|firing| serde_json::to_value(firing).ok()),
                );
                written.extend((after.tokens.iter()).map(|token| serde_json::to_value(token).ok()));
                prop_assert_eq!(read, written);
            }
            Ok(())
        })
        .unwrap();
}
