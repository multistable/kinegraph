// SPDX-License-Identifier: Apache-2.0
//! What the suite runs, and how it makes each write as a runner makes it: the graphs of the runners' fixture and of its own two documents, the settlements that it records, and each run walked by the machine's own steps from the record that its start wrote. The crate gives it beside [`suite`](crate::suite), so that an adapter's own tests walk their runs as the suite does.

mod documents;

use std::num::{NonZeroU32, NonZeroU64};
use std::time::Duration;

use access::Space;
use check::Graph;
use graphs::Name;
use kept_runs::KeptStart;
use machine::{Seen, apply, judge_start, record_after, record_at_start, root_tag, timer_key};
use runner::graph_of;
use runs::record::{PartText, Record, RecordWrite, Worker};
use runs::{
    Attempt, AttemptKey, Command, Instant, Labels, Occurrence, RunId, Settled, State, TimerKey,
    TimerName,
};
use serde_json::{Value, json};

use crate::{
    FirstLimit, HandOut, KeptAttempt, KeptLimit, KeptTimer, Limit, LiveRun, Occurrences, Recorded,
    StepWrite, Write,
};

/// The instant from which the suite counts its own: each clause starts a day after the one before it.
const FIRST: &str = "2026-12-23T09:00:00Z";

/// The suite's kit: what it runs and records, four graphs with the events that start them, the settlements that it records, and the worker that it hands attempts out to.
pub struct Kit {
    /// The thin workflow of the runners' fixture, which an order of 500 cents takes to one refund.
    pub thin: Walked,
    /// Two waits, of 60 and 30 seconds, after a start.
    pub two_waits: Walked,
    /// The suite's own document: two refunds and a wait at once.
    pub both: Walked,
    /// The suite's document of a mounted process: a refund and a wait at once, and two nodes of the process after the wait.
    pub packing: Walked,
    /// A worker's refund that succeeded, as the fixture's case `thin_big` settles its first attempt.
    pub refunded: Settled,
    /// A worker's refund that failed as `shop.busy`, retryable, as the fixture's case `thin_retried` settles its first attempt.
    pub busy: Settled,
    /// The engine's failure of an attempt that no worker was handed in its `timeout_seconds`, `attempt.no_worker`.
    pub no_worker: Settled,
    /// The worker that the suite hands an attempt out to, where it hands one out to a worker.
    pub worker: Worker,
    /// The instant from which the suite counts.
    first: Instant,
}

/// A graph that the suite walks, with the event that starts each of its runs.
pub struct Walked {
    /// The checked graph.
    graph: Graph,
    /// The event of its one trigger.
    event: Value,
}

impl Kit {
    /// Returns what the suite runs, or none where a text of its own, or of the fixture, is not what it is to be.
    #[must_use]
    pub fn new() -> Option<Self> {
        let (thin_big, two_waits) = (runner::case("thin_big")?, runner::case("two_waits")?);
        let retried = runner::case("thin_retried")?;
        let busy = retried.settlement(&Name("refund".to_owned()), NonZeroU32::MIN)?;
        let refunded = thin_big
            .settlement(&Name("refund".to_owned()), NonZeroU32::MIN)?
            .clone();
        let no_worker = Limit::Wait.failure().made();
        Some(Self {
            thin: Walked {
                graph: thin_big.graph()?,
                event: thin_big.event.clone(),
            },
            two_waits: Walked {
                graph: two_waits.graph()?,
                event: two_waits.event.clone(),
            },
            both: Walked {
                graph: graph_of(documents::BOTH, thin_big.manifests)?,
                event: json!({}),
            },
            packing: Walked {
                graph: graph_of(
                    documents::PACKING,
                    &[thin_big.manifests, &[documents::PACK]].concat(),
                )?,
                event: json!({}),
            },
            refunded,
            busy: busy.clone(),
            no_worker: Settled::Made(no_worker),
            worker: Worker {
                name: "refunds-1".to_owned(),
                build: "4fc4313".to_owned(),
            },
            first: FIRST.parse().ok()?,
        })
    }

    /// Returns the instant `seconds` after the start of the clause's day `day`.
    #[must_use]
    pub fn at(&self, day: u64, seconds: u64) -> Instant {
        self.first
            .later_by(Duration::from_secs(day * 86_400 + seconds))
    }
}

/// A run as the suite walks it, as a runner would: what its store was asked to record, the occurrences that were taken, the machine's state after the last step, and the record of the last write that the store kept.
#[derive(Clone)]
pub struct Walk<'a> {
    /// The graph that it runs.
    graph: &'a Graph,
    /// Its space.
    pub space: Space,
    /// Its id.
    pub run: RunId,
    /// What the runner saw of its start.
    seen: Seen,
    /// The start that kept it.
    start: KeptStart,
    /// The machine's state after the last step, none before the first.
    state: Option<State>,
    /// The record that the store holds.
    pub record: Record,
    /// Each occurrence that was recorded, in the order of their numbers, the start's `started` first.
    recorded: Vec<Recorded>,
    /// How many were taken.
    taken: u64,
    /// Each attempt that a step asked for.
    attempts: Vec<Attempt>,
    /// Each timer that a step set, with its instant.
    timers: Vec<(TimerKey, Instant)>,
}

/// A step that the suite made and has not yet seen kept: the state and the record after it, and the commands that it asked for.
pub struct Stepped {
    /// The state after it.
    state: State,
    /// The record after it.
    record: Record,
    /// What it asked for.
    commands: Vec<Command>,
    /// Each occurrence that it records itself, with its instant ([`Write::NoRunner`]).
    records: Vec<(Occurrence, Instant)>,
}

impl<'a> Walk<'a> {
    /// Returns the run `run` of `walked`'s graph in `space`, started at `at`, with the record that its start writes; none where the machine does not start it.
    #[must_use]
    pub fn start(walked: &'a Walked, space: &Space, run: &str, at: Instant) -> Option<Self> {
        let graph = &walked.graph;
        let run = RunId(run.to_owned());
        let started = judge_start(
            graph,
            run.clone(),
            space.clone(),
            None,
            walked.event.clone(),
        )
        .ok()?;
        let seen = Seen {
            workflow: graph.name().clone(),
            key: None,
            started_by: None,
            labels: Labels::default(),
        };
        let record = record_at_start(graph.digest(), &started, at, &seen);
        let start = KeptStart {
            workflow: graph.name().clone(),
            key: None,
            revision: graph.digest().clone(),
            started: started.clone(),
            at,
            record: RecordWrite::of(&record, None),
        };
        Some(Self {
            graph,
            space: space.clone(),
            run,
            seen,
            start,
            state: None,
            record,
            recorded: vec![Recorded {
                number: NonZeroU64::MIN,
                at,
                occurrence: Occurrence::Started(started),
            }],
            taken: 0,
            attempts: Vec::new(),
            timers: Vec::new(),
        })
    }

    /// Returns the start that keeps the run.
    #[must_use]
    pub const fn kept_start(&self) -> &KeptStart {
        &self.start
    }

    /// Notes that the store recorded `occurrence` for the run at `at`, as its next.
    pub fn recorded(&mut self, occurrence: Occurrence, at: Instant) {
        let number =
            (self.recorded.last()).map_or(NonZeroU64::MIN, |last| last.number.saturating_add(1));
        self.recorded.push(Recorded {
            number,
            at,
            occurrence,
        });
    }

    /// Returns the step that takes the next occurrence, at the instant at which it was recorded, with what it writes; none where none is recorded or the machine does not take it. The step is made a second after the last occurrence was recorded, the instant at which it records what it records itself.
    #[must_use]
    pub fn next_step(&self) -> Option<(StepWrite, Stepped)> {
        let next =
            (self.recorded.iter()).find(|recorded| recorded.number.get() == self.taken + 1)?;
        let step = apply(
            self.graph,
            self.graph.digest(),
            self.state.as_ref(),
            &next.occurrence,
            next.at,
        )
        .ok()?;
        let after = record_after(
            &self.record,
            self.graph,
            &next.occurrence,
            next.at,
            &step,
            &self.seen,
        );
        let written = StepWrite::new(next.number, &step.commands, &self.record, &after)?
            .with_no_runner(self.graph, self.made_at()?);
        let records = (written.writes().iter())
            .filter_map(|write| match write {
                Write::NoRunner(none) => Some((none.occurrence(), none.at())),
                Write::Attempt(_) | Write::Timer { key: _, at: _ } => None,
            })
            .collect();
        let stepped = Stepped {
            state: step.state,
            record: after,
            commands: step.commands,
            records,
        };
        Some((written, stepped))
    }

    /// Notes that the store kept `stepped`.
    pub fn stepped(&mut self, stepped: Stepped) {
        for command in &stepped.commands {
            match command {
                Command::Run(attempt) => self.attempts.push(attempt.clone()),
                Command::SetTimer { key, at } => self.timers.push((key.clone(), *at)),
                Command::Cancel { key: _ } | Command::Finish { key: _, ended: _ } => {}
            }
        }
        for (occurrence, at) in stepped.records {
            self.recorded(occurrence, at);
        }
        self.state = Some(stepped.state);
        self.record = stepped.record;
        self.taken += 1;
    }

    /// Returns the hand-out of the attempt that the step asked for at `node`, at `at`, to `worker` where one is handed it, with the record after it; none where the run has no such attempt or the machine's record does not change.
    #[must_use]
    pub fn hand_out(
        &self,
        node: &str,
        worker: Option<&Worker>,
        at: Instant,
    ) -> Option<(HandOut, Record)> {
        HandOut::new(&self.record, self.attempt(node)?, worker, at)
    }

    /// Returns the step that takes the next occurrence made from the record above the run's, to the record above the one that the step gives: each number, and each part's `changed`, one greater.
    #[must_use]
    pub fn raised_step(&self) -> Option<StepWrite> {
        let (step, stepped) = self.next_step()?;
        let (before, after) = (raised(&self.record)?, raised(&stepped.record)?);
        let raised = StepWrite::new(step.taken(), &stepped.commands, &before, &after)?;
        Some(raised.with_no_runner(self.graph, self.made_at()?))
    }

    /// Returns the instant at which the run's next step is made: a second after its last occurrence was recorded.
    fn made_at(&self) -> Option<Instant> {
        Some(self.recorded.last()?.at.later_by(Duration::from_secs(1)))
    }

    /// Returns the hand-out of the attempt that the step asked for at `node`, at `at`, to `worker` where one is handed it, made from the record above the run's: its number, and each part's `changed`, one greater.
    #[must_use]
    pub fn raised_hand_out(
        &self,
        node: &str,
        worker: Option<&Worker>,
        at: Instant,
    ) -> Option<HandOut> {
        HandOut::new(&raised(&self.record)?, self.attempt(node)?, worker, at)
            .map(|(hand_out, _)| hand_out)
    }

    /// Notes that the store kept a hand-out, whose record is `record`.
    pub fn handed_out(&mut self, record: Record) {
        self.record = record;
    }

    /// Returns the newest attempt that a step asked for at `node`.
    #[must_use]
    pub fn attempt(&self, node: &str) -> Option<&Attempt> {
        (self.attempts.iter()).rfind(|attempt| attempt.node.0 == node)
    }

    /// Returns the key of the timer of the wait `node`, as the machine makes it.
    #[must_use]
    pub fn timer(&self, node: &str) -> TimerKey {
        let node = Name(node.to_owned());
        timer_key(
            &self.run,
            &node,
            &root_tag(),
            TimerName::Wait,
            NonZeroU32::MIN,
        )
    }

    /// Returns the timer `key` as the store keeps it, at its instant.
    #[must_use]
    pub fn kept_timer(&self, key: &TimerKey) -> Option<KeptTimer> {
        let (_, at) = (self.timers.iter()).find(|(set, _)| set == key)?;
        Some(KeptTimer {
            space: self.space.clone(),
            run: self.run.clone(),
            key: key.clone(),
            at: *at,
        })
    }

    /// Returns the newest attempt at `node` as the limits' read gives it, past `limit` at `at`.
    #[must_use]
    pub fn kept_limit(&self, node: &str, limit: Limit, at: Instant) -> Option<KeptLimit> {
        Some(KeptLimit {
            space: self.space.clone(),
            run: self.run.clone(),
            key: self.attempt(node)?.key.clone(),
            first: FirstLimit { limit, at },
        })
    }

    /// Returns the run as `live` answers it while it is live.
    #[must_use]
    pub fn live(&self) -> LiveRun {
        LiveRun {
            space: self.space.clone(),
            run: self.run.clone(),
            revision: self.graph.digest().clone(),
            taken: NonZeroU64::new(self.taken),
        }
    }

    /// Returns the run's occurrences as the store holds them while the run is live.
    #[must_use]
    pub fn occurrences(&self) -> Occurrences {
        Occurrences {
            taken: NonZeroU64::new(self.taken),
            recorded: self.recorded.clone(),
        }
    }

    /// Returns the record as `KeptRuns::parts` gives it whole: its parts in the order of [`PartText::order`].
    #[must_use]
    pub fn parts(&self) -> kept_runs::KeptParts {
        let mut parts = self.record.parts();
        parts.sort_by(|one, other| one.order().cmp(&other.order()));
        kept_runs::KeptParts {
            number: self.record.number,
            parts,
        }
    }

    /// Returns the attempt at `node` as the store keeps it, handed out at `handed_out_at`, ended or not as `stands` says, with its text where the run is live.
    #[must_use]
    pub fn kept_attempt(
        &self,
        node: &str,
        handed_out_at: Option<Instant>,
        stands: AttemptStands,
    ) -> Option<KeptAttempt> {
        let attempt = self.attempt(node)?;
        let (ended, attempt) = match stands {
            AttemptStands::Open => (false, Some(attempt.clone())),
            AttemptStands::Ended => (true, Some(attempt.clone())),
            AttemptStands::RunEnded => (true, None),
        };
        Some(KeptAttempt {
            run: self.run.clone(),
            handed_out_at,
            ended,
            attempt,
        })
    }

    /// Returns a write of the record past the one that the store holds: the run's own fields again, changed at the next number.
    #[must_use]
    pub fn past(&self) -> Option<RecordWrite> {
        let number = self.record.number.checked_add(1)?;
        let run: Vec<PartText> = (self.record.parts().into_iter())
            .filter(|part| part.kind == runs::record::PartKind::RUN)
            .map(|part| PartText {
                changed: number,
                ..part
            })
            .collect();
        Some(RecordWrite {
            number,
            parts: run,
            ends: false,
        })
    }
}

/// How far an attempt has ended, as the store keeps it.
#[derive(Clone, Copy)]
pub enum AttemptStands {
    /// It is open.
    Open,
    /// It has ended, and its run is live.
    Ended,
    /// Its run has ended.
    RunEnded,
}

/// Returns a step that takes `taken` in place of the occurrence that `step` takes, with its writes and its record's: the suite's alone, so that the walk gives no adapter a step whose `taken` nothing checked.
#[must_use]
pub(crate) fn taking(step: &StepWrite, taken: u64) -> Option<StepWrite> {
    Some(step.taking(NonZeroU64::new(taken)?))
}

/// Returns `record` raised by one: its number, and the `changed` of each of its parts, one greater.
fn raised(record: &Record) -> Option<Record> {
    let mut raised = record.clone();
    raised.number = record.number.checked_add(1)?;
    raised.run.changed = record.run.changed.checked_add(1)?;
    for firing in &mut raised.firings {
        firing.changed = firing.changed.checked_add(1)?;
    }
    for token in &mut raised.tokens {
        token.changed = token.changed.checked_add(1)?;
    }
    for message in &mut raised.messages {
        message.changed = message.changed.checked_add(1)?;
    }
    Some(raised)
}

/// Returns an attempt's key that no step of the suite asks for.
#[must_use]
pub fn unknown_attempt() -> AttemptKey {
    AttemptKey("never-asked-for".to_owned())
}

/// Returns a timer's key that no step of the suite sets.
#[must_use]
pub fn unknown_timer() -> TimerKey {
    TimerKey("never-set".to_owned())
}
