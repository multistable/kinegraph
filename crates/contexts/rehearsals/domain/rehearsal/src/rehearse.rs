// SPDX-License-Identifier: Apache-2.0
//! The rehearsal (scenario §1, §2, §4, §6): a scenario that fits its document, run on the machine as a runner runs one, with a clock that it holds and stand-ins in place of a node's work, and what it gives.
//!
//! The run's start is judged as any start is; a start that is refused makes no run. The run then takes, one at a time, what is due soonest, each as the occurrence that the machine is given with that instant as `now`, and stops where it ends, or where the machine asks for the work of a node that has neither a stand-in nor an example. After each step the run's record is worked out as a runner works it out, and no job of it is handed out, since a rehearsal has no worker. A rehearsal that stops so reads `status` among its expectations.
//!
//! The start is judged first, and a start that is refused is answered as `refused`, whatever else the scenario holds, since no run is made and nothing is compared. Otherwise what this build does not carry out is answered once and whole, before anything after the start is applied: what the graph holds that the machine refuses at the start, every arrival, since the machine takes none yet, and an expectation of `tokens` that holds an entry, since no token is compared yet.

mod answer;
mod due;

use std::collections::BTreeSet;

use access::Space;
use machine::{NotApplied, NotCarriedOut, Seen, Step, apply, judge_start, record_after};
use pointer::Pointer;
use rehearsals::{Difference, Expect, Rehearsed, Scenario};
use runs::record::Record;
use runs::{Command, GivenInstant, Instant, Occurrence, RunId, State, Status};
use serde_json::{Map, Value};

use crate::{Fault, Fitted};

use self::answer::answered;
use self::due::Due;

/// The id of the run that is rehearsed, and the name that its record writes for who acted (scenario §1).
const REHEARSAL: &str = "rehearsal";

/// The instant at which the run starts where the scenario names none (scenario §1).
const AT_LEFT_OUT: &str = "2000-01-01T00:00:00Z";

/// Why a scenario that fits its document is not rehearsed: what this build does not carry out, which the rehearsal answers in place of a result, or a fault of the program's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRehearsed {
    /// The scenario, or its graph, holds what this build does not carry out, and its start is not refused: each such thing, the graph's first, as the machine's start names them, then each arrival in the list's order, then an expectation of `tokens` that holds an entry. It is answered once the start is judged, and nothing after the start is applied. It is this build's limit and the rehearsal's own answer, which nothing published says, and the set of scenarios that it is given for only shrinks.
    NotCarriedOut(Vec<Uncarried>),
    /// The program met a fault of its own, which the scenario's author cannot mend.
    Fault(Fault),
}

/// One thing that a scenario, or its graph, holds and that this build does not carry out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Uncarried {
    /// What the graph holds that the machine refuses at the run's start ([`NotApplied::NotCarriedOut`]).
    Graph(NotCarriedOut),
    /// An arrival (scenario §3), which the machine takes none of yet: each of the three comes with the change that gives the machine its occurrence.
    Arrival {
        /// The arrival, under `/arrivals`.
        at: Pointer,
    },
    /// The expectation of `tokens` (scenario §5), where it holds an entry: the rehearsal compares no token yet, so it would find no difference of one. It comes with the change that reads the list against the record.
    Tokens {
        /// The expectation, under `/expect`.
        at: Pointer,
    },
}

/// Rehearses `fitted` (scenario §4, §6): judges its start, runs it on the machine with the clock that the rehearsal holds, answers each attempt from the node's stand-in or its kind's first example, and gives how the rehearsal stopped, with the run's record and the differences that it found.
///
/// The run has the id `rehearsal`, the revision that `fitted` holds, and the scenario's `space`, `at` and `event`, or `rehearsal`, `2000-01-01T00:00:00Z` and an empty object where it leaves each out; its record names `rehearsal` as who started it (scenario §1). A start that is refused gives `refused`, whatever else the scenario holds. A run that ends gives `ended`, and the expectation of `status` is read against it. Where the machine asks for the work of a node that has neither a stand-in nor an example, the rehearsal stops there as `unanswered`, and compares nothing.
///
/// It reads nothing but its argument: the same scenario, with the same revision, gives the same result (law N1).
///
/// # Errors
///
/// [`NotRehearsed::NotCarriedOut`], where the scenario or its graph holds what this build does not carry out; and [`NotRehearsed::Fault`], where the program meets a fault of its own, which no input is known to reach.
pub fn rehearse(fitted: &Fitted) -> Result<Rehearsed, NotRehearsed> {
    let scenario = &fitted.scenario;
    let graph = fitted.revision.graph();
    let (space, at) = left_out(scenario).map_err(NotRehearsed::Fault)?;
    let event = (scenario.event.clone()).unwrap_or_else(|| Value::Object(Map::new()));
    let run = RunId(REHEARSAL.to_owned());
    let started = match judge_start(graph, run, space, Some(&fitted.trigger), event) {
        Ok(started) => Occurrence::Started(started),
        Err(refusal) => {
            return Ok(Rehearsed::Refused {
                scenario: scenario.name.clone(),
                refusal,
                differences: [],
            });
        }
    };
    let seen = Seen {
        workflow: graph.name().clone(),
        key: None,
        started_by: Some(REHEARSAL.to_owned()),
        labels: runs::Labels::default(),
        handed_out: BTreeSet::new(),
    };
    let mut step = first_step(fitted, &started, at)?;
    let mut record = record_after(None, graph, &started, at, &step, &seen);
    let mut due = Due::default();
    loop {
        if let Some(stopped) = owe(fitted, &mut due, &step, &record)? {
            return Ok(stopped);
        }
        let Some((now, occurrence)) = due.next() else {
            return Err(NotRehearsed::Fault(Fault::NothingDue));
        };
        let before = (step.state, record);
        step = apply(
            graph,
            fitted.revision.digest(),
            Some(&before.0),
            &occurrence,
            now,
        )
        .map_err(|not| NotRehearsed::Fault(Fault::NotApplied(not)))?;
        record = record_after(Some(&before.1), graph, &occurrence, now, &step, &seen);
    }
}

/// Returns the space and the instant of the run's start: the scenario's, or `rehearsal` and `2000-01-01T00:00:00Z` where it leaves each out (scenario §1).
///
/// # Errors
///
/// [`Fault::LeftOut`], where the rehearsal's own word for a field left out is not read as one.
fn left_out(scenario: &Scenario) -> Result<(Space, Instant), Fault> {
    let space = match &scenario.space {
        Some(space) => space.clone(),
        None => REHEARSAL.parse().map_err(|_| Fault::LeftOut)?,
    };
    let at = match scenario.at {
        Some(at) => at,
        None => AT_LEFT_OUT.parse().map_err(|_| Fault::LeftOut)?,
    };
    Ok((space, GivenInstant::instant(at)))
}

/// Returns the step that the run's start makes, or what this build does not carry out: what the machine refuses of the graph at the start, each arrival, and an expectation of `tokens` that holds an entry, all together.
fn first_step(fitted: &Fitted, started: &Occurrence, at: Instant) -> Result<Step, NotRehearsed> {
    let step = apply(
        fitted.revision.graph(),
        fitted.revision.digest(),
        None,
        started,
        at,
    );
    let (step, mut uncarried) = match step {
        Ok(step) => (Some(step), Vec::new()),
        Err(NotApplied::NotCarriedOut(things)) => {
            (None, things.into_iter().map(Uncarried::Graph).collect())
        }
        Err(not) => return Err(NotRehearsed::Fault(Fault::NotApplied(not))),
    };
    let arrivals = (fitted.scenario.arrivals.iter().flatten()).enumerate();
    uncarried.extend(arrivals.map(|(index, _)| Uncarried::Arrival {
        at: Pointer::root().key("arrivals").index(index),
    }));
    let tokens = (fitted.scenario.expect.as_ref()).and_then(|expect| expect.tokens.as_ref());
    if tokens.is_some_and(|tokens| !tokens.is_empty()) {
        uncarried.push(Uncarried::Tokens {
            at: Pointer::root().key("expect").key("tokens"),
        });
    }
    match step {
        Some(step) if uncarried.is_empty() => Ok(step),
        Some(_) | None => Err(NotRehearsed::NotCarriedOut(uncarried)),
    }
}

/// Owes what each of `step`'s commands calls for, in their order (scenario §4), and returns how the rehearsal stops after it, where it does: as `ended`, where the step ends the run, with `record`, the run's record after it; else as `unanswered`, where it asks for the work of a node that has neither a stand-in nor an example; else nothing, and the rehearsal goes on.
fn owe(
    fitted: &Fitted,
    due: &mut Due,
    step: &Step,
    record: &Record,
) -> Result<Option<Rehearsed>, NotRehearsed> {
    let scenario = fitted.scenario.name.clone();
    if step
        .commands
        .iter()
        .any(|command| matches!(command, Command::Finish { key: _, ended: _ }))
    {
        let differences = differences(fitted.scenario.expect.as_ref(), &step.state);
        return Ok(Some(Rehearsed::Ended {
            scenario,
            record: record.clone(),
            differences,
        }));
    }
    for command in &step.commands {
        match command {
            Command::Run(attempt) => {
                match answered(fitted, attempt).map_err(NotRehearsed::Fault)? {
                    Some(settlement) => due.owe(
                        attempt.not_before,
                        Occurrence::AttemptSettled {
                            key: attempt.key.clone(),
                            settlement,
                        },
                    ),
                    None => {
                        return Ok(Some(Rehearsed::Unanswered {
                            scenario,
                            node: attempt.node.clone(),
                            record: record.clone(),
                            differences: [],
                        }));
                    }
                }
            }
            Command::SetTimer { key, at } => {
                due.owe(*at, Occurrence::TimerFired { key: key.clone() });
            }
            Command::Finish { key: _, ended: _ } => {}
        }
    }
    Ok(None)
}

/// Returns each way in which the run that `state` holds is not what `expect` expects, in the order of the expectations (scenario §5, §6): of `status`, the run's status where it is another.
fn differences(expect: Option<&Expect>, state: &State) -> Vec<Difference> {
    let found: Status = state.status;
    (expect.and_then(|expect| expect.status))
        .filter(|expected| *expected != found)
        .map(|expected| Difference::Status {
            at: Pointer::root().key("expect").key("status"),
            expected,
            found,
        })
        .into_iter()
        .collect()
}
