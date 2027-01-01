// SPDX-License-Identifier: Apache-2.0
//! The rehearsal (scenario §1, §2, §4, §6): a scenario that fits its document, run on the machine as a runner runs one, with a clock that it holds and stand-ins in place of a node's work, and what it gives.
//!
//! The run's start is judged as any start is; a start that is refused makes no run. The run then takes, one at a time, what is due soonest, an arrival before what a step calls for at the same instant, each as the occurrence that the machine is given with that instant as `now`, and stops where it ends, where it is live and nothing more is due, or where the machine asks for the work of a node that has neither a stand-in nor an example. Where the run ends while arrivals are due, each is made at its instant before the rehearsal stops, and is answered as of a run that has ended. The run's record is written first as the start is, numbered 1, and worked out after each step from the one before it, as a runner writes and works it out, and no job of it is handed out, since a rehearsal has no worker. A rehearsal that stops as `ended` or as `waiting` reads its expectations against the record: `status`, and `tokens` in order ([`expect`]).
//!
//! The start is judged first, and a start that is refused is answered as `refused`, whatever else the scenario holds, since no run is made and nothing is compared. Otherwise what this build does not carry out is answered once and whole, before anything after the start is applied: what the graph holds that the machine refuses at the start, and each arrival but a message for a receive ([`arrivals`]).

mod answer;
mod arrivals;
mod due;
mod emissions;
mod expect;
mod steps;

use std::collections::BTreeMap;

use access::Space;
use graphs::Name;
use machine::{
    NotApplied, NotCarriedOut, Seen, Step, apply, judge_start, record_after, record_at_start,
};
use pointer::Pointer;
use rehearsals::{ArrivalReply, Difference, Rehearsed, Scenario};
use runs::record::Record;
use runs::{Command, GivenInstant, Instant, Occurrence, RunId};
use serde_json::{Map, Value};

use crate::{Fault, Fitted};

use self::answer::answered;
use self::arrivals::arriving;
use self::due::{Due, NextDue};
use self::expect::differences;

pub use self::steps::{StepMade, Steps};

/// The id of the run that is rehearsed, and the name that its record writes for who acted (scenario §1).
const REHEARSAL: &str = "rehearsal";

/// The instant at which the run starts where the scenario names none (scenario §1).
const AT_LEFT_OUT: &str = "2000-01-01T00:00:00Z";

/// Why a scenario that fits its document is not rehearsed: what this build does not carry out, which the rehearsal answers in place of what a rehearsal gives, or a fault of the program's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRehearsed {
    /// The scenario, or its graph, holds what this build does not carry out, and its start is not refused: each such thing, the graph's first, as the machine's start names them, and then each arrival in the list's order. It is answered once the start is judged, and nothing after the start is applied. It is this build's limit and the rehearsal's own answer, which nothing published says.
    NotCarriedOut(Vec<Uncarried>),
    /// The program met a fault of its own, which the scenario's author cannot mend.
    Fault(Fault),
}

/// One thing that a scenario, or its graph, holds and that this build does not carry out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Uncarried {
    /// What the graph holds that the machine refuses at the run's start ([`NotApplied::NotCarriedOut`]).
    Graph(NotCarriedOut),
    /// An arrival (scenario §3) that is no message for a receive: a message for a process, a person's answer, or a request to stop.
    Arrival {
        /// The arrival, under `/arrivals`.
        at: Pointer,
    },
}

/// Rehearses `fitted` (scenario §4, §6): judges its start, runs it on the machine with the clock that the rehearsal holds, answers each node's work from its stand-in or its kind's first example, and gives how the rehearsal stopped, with the run's record and the differences that it found.
///
/// The run has the id `rehearsal`, the revision that `fitted` holds, and the scenario's `space`, `at` and `event`, or `rehearsal`, `2000-01-01T00:00:00Z` and an empty object where it leaves each out; its record names `rehearsal` as who started it (scenario §1). A start that is refused gives `refused`, whatever else the scenario holds. A run that ends gives `ended`, once each arrival that is due after its end is made, and one that is live with nothing more due `waiting`, and the expectations of either are read against its record: `status`, and `tokens` in order (scenario §5). Where the machine asks for the work of a node that has neither a stand-in nor an example, the rehearsal stops there as `unanswered`, and compares nothing. What each arrival that was made is answered stands in `arrivals`, in the list's order.
///
/// It reads nothing but its argument: the same scenario, with the same revision, gives the same (law N1).
///
/// # Errors
///
/// [`NotRehearsed::NotCarriedOut`], where the scenario or its graph holds what this build does not carry out; and [`NotRehearsed::Fault`], where the program meets a fault of its own, which no input is known to reach.
pub fn rehearse(fitted: &Fitted) -> Result<Rehearsed, NotRehearsed> {
    rehearse_steps(fitted).map(|steps| steps.rehearsed)
}

/// Rehearses `fitted` as [`rehearse`] does, and gives also the steps that the rehearsal made: each occurrence that it gave the machine, in the order given, with its instant and the commands that its step asked for. A start that is refused makes no step; a run that ends gives each step through the one that asked `finish`, and then one for each arrival that was due after it, which changes nothing; one that stops as `waiting`, each that it made; and one that stops as `unanswered`, each through the one that asked for the work that nothing answers.
///
/// # Errors
///
/// As [`rehearse`]'s.
pub fn rehearse_steps(fitted: &Fitted) -> Result<Steps, NotRehearsed> {
    let scenario = &fitted.scenario;
    let graph = fitted.revision.graph();
    let (space, at) = left_out(scenario).map_err(NotRehearsed::Fault)?;
    let event = (scenario.event.clone()).unwrap_or_else(|| Value::Object(Map::new()));
    let run = RunId(REHEARSAL.to_owned());
    let started = match judge_start(graph, run, space, Some(&fitted.trigger), event) {
        Ok(started) => started,
        Err(refusal) => {
            return Ok(Steps {
                rehearsed: Rehearsed::Refused {
                    scenario: scenario.name.clone(),
                    refusal,
                    arrivals: [],
                    differences: [],
                },
                made: Vec::new(),
            });
        }
    };
    let seen = Seen {
        workflow: graph.name().clone(),
        key: None,
        started_by: Some(REHEARSAL.to_owned()),
        labels: runs::Labels::default(),
    };
    let pending = record_at_start(fitted.revision.digest(), &started, at, &seen);
    let started = Occurrence::Started(started);
    let mut due = Due::default();
    let step = first_step(fitted, &started, at, &mut due)?;
    let mut live = Live {
        fitted,
        record: record_after(&pending, graph, &started, at, &step, &seen),
        made: vec![StepMade {
            occurrence: started,
            at,
            commands: step.commands.clone(),
        }],
        step,
        seen,
        answered: BTreeMap::new(),
    };
    let stopped = loop {
        if let Some(stopped) = owe(fitted, &mut due, &live.step)? {
            break stopped;
        }
        let Some(owed) = due.next() else {
            break Stopped::Waiting;
        };
        live.take(owed)?;
    };
    if let Stopped::Ended = stopped {
        while let Some(arrival) = due.next_arrival() {
            live.take(arrival)?;
        }
    }
    Ok(live.stopped(stopped))
}

/// How a rehearsal whose run has started stops (scenario §6).
enum Stopped {
    /// The run ended.
    Ended,
    /// The run is live, and nothing more is due.
    Waiting,
    /// The machine asked for the work of the node, which has neither a stand-in nor an example.
    Unanswered(Name),
}

/// A rehearsal whose run has started, on its way from one step to the next.
struct Live<'f> {
    /// The scenario, fitted to its document.
    fitted: &'f Fitted,
    /// What the record says of the run beside what the machine gives.
    seen: Seen,
    /// The newest step, with the run's state after it.
    step: Step,
    /// The run's record after that step.
    record: Record,
    /// Each step that the rehearsal made, in the order made.
    made: Vec<StepMade>,
    /// What each arrival that was made is answered, by the number of its owing, whose order is that of the scenario's list.
    answered: BTreeMap<u64, ArrivalReply>,
}

impl Live<'_> {
    /// Gives the machine what `owed` is, at its instant, and works out the run's record after the step.
    ///
    /// # Errors
    ///
    /// [`Fault::NotApplied`], where the machine does not apply it.
    fn take(&mut self, owed: NextDue) -> Result<(), NotRehearsed> {
        let NextDue {
            number,
            at,
            occurrence,
        } = owed;
        let revision = &self.fitted.revision;
        let step = apply(
            revision.graph(),
            revision.digest(),
            Some(&self.step.state),
            &occurrence,
            at,
        )
        .map_err(|not| NotRehearsed::Fault(Fault::NotApplied(not)))?;
        let graph = revision.graph();
        self.record = record_after(&self.record, graph, &occurrence, at, &step, &self.seen);
        self.answered
            .extend((step.message.clone()).map(|message| (number, ArrivalReply::Message(message))));
        self.made.push(StepMade {
            occurrence,
            at,
            commands: step.commands.clone(),
        });
        self.step = step;
        Ok(())
    }

    /// Returns what the rehearsal gives where it stops as `stopped` says, with the steps that it made: what each arrival is answered, the run's record, and, where its expectations are read, the differences that they find.
    fn stopped(self, stopped: Stopped) -> Steps {
        let scenario = self.fitted.scenario.name.clone();
        let found = self.found();
        let arrivals = self.answered.into_values().collect();
        let record = self.record;
        let rehearsed = match stopped {
            Stopped::Ended => Rehearsed::Ended {
                scenario,
                arrivals,
                record,
                differences: found,
            },
            Stopped::Waiting => Rehearsed::Waiting {
                scenario,
                arrivals,
                record,
                differences: found,
            },
            Stopped::Unanswered(node) => Rehearsed::Unanswered {
                scenario,
                node,
                arrivals,
                record,
                differences: [],
            },
        };
        Steps {
            rehearsed,
            made: self.made,
        }
    }

    /// Returns the differences between what happened and what the scenario expects, where the rehearsal stops after the newest step (scenario §5, §6).
    fn found(&self) -> Vec<Difference> {
        let expect = self.fitted.scenario.expect.as_ref();
        differences(expect, self.step.state.status, &self.record.tokens)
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

/// Returns the step that the run's start makes, once `due` owes each of the scenario's arrivals, in the list's order and so before anything that a step calls for (scenario §4); or what this build does not carry out: what the machine refuses of the graph at the start, and each arrival that is no message for a receive, all together.
fn first_step(
    fitted: &Fitted,
    started: &Occurrence,
    at: Instant,
    due: &mut Due,
) -> Result<Step, NotRehearsed> {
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
    let arrivals = fitted.scenario.arrivals.as_deref().unwrap_or_default();
    for arrival in arriving(arrivals, at) {
        match arrival {
            Ok((at, occurrence)) => due.owe(at, occurrence),
            Err(arrival) => uncarried.push(arrival),
        }
    }
    match step {
        Some(step) if uncarried.is_empty() => Ok(step),
        Some(_) | None => Err(NotRehearsed::NotCarriedOut(uncarried)),
    }
}

/// Owes what each of `step`'s commands calls for, in their order (scenario §4), and returns how the rehearsal stops after it, where it does: as `ended`, where the step ends the run; else as `unanswered`, where it asks for the work of a node that has neither a stand-in nor an example; else nothing, and the rehearsal goes on.
fn owe(fitted: &Fitted, due: &mut Due, step: &Step) -> Result<Option<Stopped>, NotRehearsed> {
    if step
        .commands
        .iter()
        .any(|command| matches!(command, Command::Finish { key: _, ended: _ }))
    {
        return Ok(Some(Stopped::Ended));
    }
    for command in &step.commands {
        match command {
            Command::Run(attempt) => {
                match answered(fitted, attempt).map_err(NotRehearsed::Fault)? {
                    Some(owed) => {
                        for (at, occurrence) in owed {
                            due.owe(at, occurrence);
                        }
                    }
                    None => return Ok(Some(Stopped::Unanswered(attempt.node.clone()))),
                }
            }
            Command::SetTimer { key, at } => {
                due.owe(*at, Occurrence::TimerFired { key: key.clone() });
            }
            Command::Cancel { key: _ } | Command::Finish { key: _, ended: _ } => {}
        }
    }
    Ok(None)
}
