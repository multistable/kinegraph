// SPDX-License-Identifier: Apache-2.0
//! A driver over the machine's own steps, with no runner around them: it judges the case's start, applies each occurrence at its instant as a runner takes them, soonest first and in the order owed where two are due at once, settles each attempt as the case says, takes each message of the case at its place, one that comes before the first step after it, and writes the record as the start is taken and works it out after each step. A plant gives it one fault of a runner. It is the port's own driver in its tests, as `keeping.rs` is the kept runs port's own adapter in theirs: a loop of its own over `apply`, with a run id of its own choosing and plants inside the loop, which no real runner can be given; the rehearsal passes the same suite in its own tests.

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::num::NonZeroU32;

use access::Space;
use check::Graph;
use graphs::Digest;
use kinegraph_runner::{Case, Driver, Place, Ran, Unfinished};
use machine::{Seen, apply, judge_start, record_after, record_at_start};
use runs::record::{Phase, Record, Status};
use runs::{
    Attempt, Command, Instant, LimitFailure, MessageReply, Occurrence, RunId, Settled, Settlement,
    State,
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
    /// It loses each message that the record holds.
    Unjudged,
    /// It answers each message `admitted`, whatever the machine made of it.
    Misanswered,
}

/// A run that the driver carries.
struct Going {
    /// The checked graph of the case's document.
    graph: Graph,
    /// The digest by which the run names its revision.
    digest: Digest,
    /// What the driver saw of the start.
    seen: Seen,
    /// The run's state, none before its first step.
    state: Option<State>,
    /// The run's record.
    record: Record,
    /// The instant of the run's last step.
    now: Instant,
    /// What the run is owed, with its instant, soonest first and then in the order owed, or in that order alone where the plant has it so.
    due: BTreeMap<(Option<Instant>, u64), (Instant, Occurrence)>,
    /// How many were owed.
    owed: u64,
    /// Each command that the run's steps asked for.
    commands: Vec<Command>,
    /// What each message was answered with.
    replies: Vec<MessageReply>,
    /// Whether a step has ended the run.
    ended: bool,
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
        let mut going = self.started(case)?;
        self.hand(&mut going, case, Place::Pending)?;
        self.hand(&mut going, case, Place::Open)?;
        let mut at_work = false;
        while !going.ended {
            let Some((place, (now, occurrence))) = going.due.pop_first() else {
                return Err(Unfinished);
            };
            let settles = matches!(
                occurrence,
                Occurrence::AttemptSettled {
                    key: _,
                    settlement: _
                }
            );
            if settles && !at_work {
                at_work = true;
                going.due.insert(place, (now, occurrence));
                self.hand(&mut going, case, Place::AtWork)?;
                continue;
            }
            self.take(&mut going, case, &occurrence, now)?;
        }
        self.hand(&mut going, case, Place::Ended)?;
        Ok(self.ran(RunId(self.run.to_owned()), going))
    }

    /// Returns the run of `case` once its first step is made.
    fn started(&self, case: &Case) -> Result<Going, Unfinished> {
        let graph = case.graph().unwrap();
        let digest: Digest = format!("sha256:{}", "a".repeat(64)).parse().unwrap();
        let space: Space = "shop".parse().unwrap();
        let at: Instant = "2026-12-23T09:00:00Z".parse().unwrap();
        let run = RunId(self.run.to_owned());
        let started =
            judge_start(&graph, run, space, None, case.event.clone()).map_err(|_| Unfinished)?;
        let seen = Seen {
            workflow: graph.name().clone(),
            key: None,
            started_by: None,
            labels: runs::Labels::default(),
        };
        let mut going = Going {
            record: record_at_start(&digest, &started, at, &seen),
            graph,
            digest,
            seen,
            state: None,
            now: at,
            due: BTreeMap::new(),
            owed: 0,
            commands: Vec::new(),
            replies: Vec::new(),
            ended: false,
        };
        self.take(&mut going, case, &Occurrence::Started(started), at)?;
        Ok(going)
    }

    /// Takes each message that `case` hands its run at `place`, one after another, at the instant of the run's last step, and keeps what each is answered with.
    fn hand(&self, going: &mut Going, case: &Case, place: Place) -> Result<(), Unfinished> {
        for message in case.sent_at(place) {
            let now = going.now;
            let reply = self.take(going, case, &Occurrence::Message(message.clone()), now)?;
            let reply = reply.ok_or(Unfinished)?;
            going.replies.push(if self.plant == Plant::Misanswered {
                MessageReply::Admitted
            } else {
                reply
            });
        }
        Ok(())
    }

    /// Makes the step of `occurrence` at `now`, works the record out after it, and keeps its commands and what each makes the run owed, in the order that the plant has; and returns what the machine made of a message.
    fn take(
        &self,
        going: &mut Going,
        case: &Case,
        occurrence: &Occurrence,
        now: Instant,
    ) -> Result<Option<MessageReply>, Unfinished> {
        let (graph, state) = (&going.graph, going.state.as_ref());
        let step = apply(graph, &going.digest, state, occurrence, now).map_err(|_| Unfinished)?;
        going.record = record_after(&going.record, graph, occurrence, now, &step, &going.seen);
        going.now = now;
        let mut asked = step.commands;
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
                // Nothing is owed for a `cancel`: the job's attempt settles, and changes nothing.
                Command::Cancel { key: _ } => continue,
                Command::SetTimer { key, at } => (*at, Occurrence::TimerFired { key: key.clone() }),
                Command::Finish { key: _, ended: _ } => {
                    going.ended = true;
                    continue;
                }
            };
            let soonest = (self.plant != Plant::AsOwed).then_some(instant);
            going
                .due
                .insert((soonest, going.owed), (instant, occurrence));
            going.owed += 1;
        }
        going.commands.extend(asked);
        going.state = Some(step.state);
        Ok(step.message)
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
            (Plant::Made, Settled::Given(Settlement::Failure(_))) => {
                Settled::Made(LimitFailure::Lost.made())
            }
            (Plant::LastSucceeds, Settled::Given(Settlement::Failure(_)))
                if attempt.attempt.get() == 3 =>
            {
                Settled::Given(Settlement::Result(json!({"refund_id": "r1"})))
            }
            (_, settled) => settled.clone(),
        })
    }

    /// Returns what the driver says that it saw of the run `run`, which ended as `going` holds it, as its plant has it.
    fn ran(&self, run: RunId, going: Going) -> Ran {
        let mut record = going.record;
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
            Plant::Unjudged => record.messages.clear(),
            Plant::Nothing
            | Plant::Reversed
            | Plant::Hidden
            | Plant::AsOwed
            | Plant::Renamed
            | Plant::Stopped
            | Plant::Made
            | Plant::FirstAlways
            | Plant::LastSucceeds
            | Plant::Misanswered => {}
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
            | Plant::Untimed
            | Plant::Unjudged
            | Plant::Misanswered => run,
        };
        Ran {
            run,
            record,
            replies: going.replies,
            commands: (self.plant != Plant::Hidden).then_some(going.commands),
        }
    }
}
