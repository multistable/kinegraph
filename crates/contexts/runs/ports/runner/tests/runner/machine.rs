// SPDX-License-Identifier: Apache-2.0
//! A driver over the machine's own steps, with no runner around them: it judges the case's start, applies each occurrence at its instant as a runner takes them, soonest first and in the order owed where two are due at once, settles each attempt as the case says, and writes the record as the start is taken and works it out after each step. A plant gives it one fault of a runner. It is the port's own driver in its tests, as `keeping.rs` is the kept deployments port's own adapter in theirs: a loop of its own over `apply`, with a run id of its own choosing and plants inside the loop, which no real runner can be given; the rehearsal passes the same suite in its own tests.

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::num::NonZeroU32;

use access::Space;
use graphs::ErrorType;
use kinegraph_runner::{Case, Driver, Ran, Unfinished};
use machine::{Seen, apply, judge_start, record_after, record_at_start};
use runs::record::{Phase, Record, Status};
use runs::{
    Attempt, Command, Error, Failure, Instant, Made, Occurrence, RunId, Settled, Settlement,
};
use serde_json::{Value, json};

/// A driver over the machine's steps, for the run `run`, with the fault that `plant` names.
pub(crate) struct Machine {
    /// The run's id.
    pub(crate) run: &'static str,
    /// The fault that the driver has.
    pub(crate) plant: Plant,
}

/// A fault of a runner that a driver is planted with.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Plant {
    /// None: the driver does as a runner must.
    Nothing,
    /// It carries out each step's commands in the reverse of their order.
    Reversed,
    /// It shows no command.
    Hidden,
    /// It loses the payload of the run's last token.
    Dropped,
    /// It takes what is due in the order in which it was owed, whatever its instant.
    AsOwed,
    /// It says another run's id than the one that its keys hold.
    Renamed,
    /// It does not run a case to its end.
    Stopped,
    /// It settles each attempt that the case settles with a worker's failure with a failure of the engine's making, `attempt.lost`.
    Made,
    /// It loses what each firing was given.
    Unconfigured,
    /// It gives the record's first firing twice.
    Doubled,
    /// It says that the run has not ended.
    Unended,
    /// It writes the record's last firing as skipped.
    Rephased,
    /// It settles every attempt with the first settlement of its node's list.
    FirstAlways,
    /// It settles a third attempt that fails as if it had succeeded, going on past the last failed attempt.
    LastSucceeds,
    /// It loses the token of each wait whose timer fired.
    Untimed,
}

impl Machine {
    /// Returns a driver for the run `run`, with no fault.
    pub(crate) fn new(run: &'static str) -> Self {
        Self {
            run,
            plant: Plant::Nothing,
        }
    }

    /// Returns a driver for the run `r1`, with the fault `plant`.
    pub(crate) fn planted(plant: Plant) -> Self {
        Self { run: "r1", plant }
    }
}

impl Driver for Machine {
    fn drive(&self, case: &Case) -> impl Future<Output = Result<Ran, Unfinished>> {
        ready(self.steps(case))
    }
}

impl Machine {
    /// Runs `case` on the machine's steps to its end, as its plant has it.
    fn steps(&self, case: &Case) -> Result<Ran, Unfinished> {
        if self.plant == Plant::Stopped {
            return Err(Unfinished);
        }
        let graph = graph(case);
        let digest: graphs::Digest = format!("sha256:{}", "a".repeat(64)).parse().unwrap();
        let space: Space = "shop".parse().unwrap();
        let at: Instant = "2026-12-23T09:00:00Z".parse().unwrap();
        let run = RunId(self.run.to_owned());
        let started = judge_start(&graph, run.clone(), space, None, case.event.clone())
            .map_err(|_| Unfinished)?;
        let seen = Seen {
            workflow: graph.name().clone(),
            key: None,
            started_by: None,
            labels: runs::Labels::default(),
        };
        let pending = record_at_start(&digest, &started, at, &seen);
        let started = Occurrence::Started(started);
        let mut step = apply(&graph, &digest, None, &started, at).map_err(|_| Unfinished)?;
        let mut record = record_after(&pending, &graph, &started, at, &step, &seen);
        let mut due = BTreeMap::new();
        let mut owed = 0_u64;
        let mut commands = Vec::new();
        loop {
            let mut asked = step.commands.clone();
            if self.plant == Plant::Reversed {
                asked.reverse();
            }
            for command in &asked {
                let (instant, occurrence) = match command {
                    Command::Run(attempt) => {
                        let settlement = self.settlement(case, attempt)?;
                        let key = attempt.key.clone();
                        let settled = Occurrence::AttemptSettled { key, settlement };
                        (attempt.not_before, settled)
                    }
                    Command::SetTimer { key, at } => {
                        (*at, Occurrence::TimerFired { key: key.clone() })
                    }
                    Command::Finish { key: _, ended: _ } => {
                        commands.extend(asked.clone());
                        return Ok(self.ran(run, record, commands));
                    }
                };
                let soonest = (self.plant != Plant::AsOwed).then_some(instant);
                due.insert((soonest, owed), (instant, occurrence));
                owed += 1;
            }
            commands.extend(asked);
            let Some((_, (now, occurrence))) = due.pop_first() else {
                return Err(Unfinished);
            };
            let state = step.state;
            step =
                apply(&graph, &digest, Some(&state), &occurrence, now).map_err(|_| Unfinished)?;
            record = record_after(&record, &graph, &occurrence, now, &step, &seen);
        }
    }

    /// Returns how `attempt` settles, as `case` says and as the plant has it.
    fn settlement(&self, case: &Case, attempt: &Attempt) -> Result<Settled, Unfinished> {
        let place = if self.plant == Plant::FirstAlways {
            NonZeroU32::MIN
        } else {
            attempt.attempt
        };
        let settled = case.settlement(&attempt.node, place).ok_or(Unfinished)?;
        Ok(match (self.plant, settled) {
            (Plant::Made, Settled::Given(Settlement::Failure(_))) => Settled::Made(
                Made::new(Failure {
                    error: Error {
                        error_type: ErrorType("attempt.lost".to_owned()),
                        message: "No beat came.".to_owned(),
                        details: None,
                    },
                    retryable: true,
                    retry_after_seconds: None,
                })
                .map_err(|_| Unfinished)?,
            ),
            (Plant::LastSucceeds, Settled::Given(Settlement::Failure(_)))
                if attempt.attempt.get() == 3 =>
            {
                Settled::Given(Settlement::Result(json!({"refund_id": "r1"})))
            }
            (_, settled) => settled.clone(),
        })
    }

    /// Returns what the driver says that it saw of the run `run`, which ended with `record` after `commands`, as its plant has it.
    fn ran(&self, run: RunId, mut record: Record, commands: Vec<Command>) -> Ran {
        match self.plant {
            Plant::Dropped => {
                if let Some(token) = record.tokens.last_mut() {
                    token.payload = Value::Null;
                }
            }
            Plant::Unconfigured => {
                for firing in &mut record.firings {
                    firing.work = None;
                }
            }
            Plant::Doubled => {
                if let Some(first) = record.firings.first().cloned() {
                    record.firings.push(first);
                }
            }
            Plant::Unended => record.run.status = Status::Running,
            Plant::Rephased => {
                if let Some(last) = record.firings.last_mut() {
                    last.phase = Phase::Skipped;
                }
            }
            Plant::Untimed => {
                (record.tokens).retain(|token| token.payload.get("resumed_at").is_none());
            }
            Plant::Nothing
            | Plant::Reversed
            | Plant::Hidden
            | Plant::AsOwed
            | Plant::Renamed
            | Plant::Stopped
            | Plant::Made
            | Plant::FirstAlways
            | Plant::LastSucceeds => {}
        }
        let run = match self.plant {
            Plant::Renamed => RunId("another".to_owned()),
            Plant::Nothing
            | Plant::Reversed
            | Plant::Hidden
            | Plant::Dropped
            | Plant::AsOwed
            | Plant::Stopped
            | Plant::Made
            | Plant::Unconfigured
            | Plant::Doubled
            | Plant::Unended
            | Plant::Rephased
            | Plant::FirstAlways
            | Plant::LastSucceeds
            | Plant::Untimed => run,
        };
        let commands = (self.plant != Plant::Hidden).then_some(commands);
        Ran {
            run,
            record,
            commands,
        }
    }
}

/// Returns the graph that the check makes of `case`'s document, beside a lock file that holds its manifests.
fn graph(case: &Case) -> check::Graph {
    let manifests: Vec<Value> = (case.manifests.iter())
        .map(|manifest| serde_json::from_str(manifest).unwrap())
        .collect();
    let lock = serde_json::json!({"lock": 1, "kinds": manifests}).to_string();
    let lock = check::check_lock_file(&check::parse(&lock, None).unwrap()).unwrap();
    check::check(&check::parse(case.document, None).unwrap(), &lock).unwrap()
}
