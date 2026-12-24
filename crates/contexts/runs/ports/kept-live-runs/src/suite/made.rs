// SPDX-License-Identifier: Apache-2.0
//! What the suite runs, and how it makes each write as a runner makes it: the graphs of the runners' fixture and of its own document, the settlements that it records, and each run walked by the machine's own steps from the record that its start wrote.

use std::num::{NonZeroU32, NonZeroU64};
use std::time::Duration;

use access::Space;
use check::Graph;
use graphs::Name;
use kept_runs::KeptStart;
use machine::{
    Seen, apply, judge_start, record_after, record_at_start, record_handed_out, root_tag, timer_key,
};
use runs::record::{PartText, Record, RecordWrite, Worker};
use runs::{
    Attempt, AttemptKey, Command, Error, Failure, Instant, Labels, Occurrence, RunId, Settled,
    State, TimerKey, TimerName,
};
use serde_json::{Value, json};

use crate::{
    HandOut, KeptAttempt, KeptTimer, LiveRun, NextWrite, Occurrences, Recorded, StepWrite, Write,
};

/// The suite's own document: after its start, two refunds of `shop.refund@1` at once, `refund` and `again`, and a wait of 30 seconds, `pause`. No document of the runners' fixture opens two attempts of one run at once, or an attempt and a timer.
const BOTH: &str = r#"{
  "kinegraph": 1,
  "name": "both",
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": "o1"}},
    {"id": "again", "kind": "shop.refund@1", "with": {"order_id": "o1"}},
    {"id": "pause", "kind": "wait@1", "with": {"duration_seconds": 30}}
  ],
  "edges": [
    {"from": "start", "to": "refund"},
    {"from": "start", "to": "again"},
    {"from": "start", "to": "pause"}
  ],
  "output": {"done": true}
}"#;

/// The instant from which the suite counts its own: each clause starts a day after the one before it.
const FIRST: &str = "2026-12-23T09:00:00Z";

/// What the suite runs: three graphs, the events that start them, and the settlements that it records.
pub(super) struct Made {
    /// The thin workflow of the runners' fixture, which an order of 500 cents takes to one refund.
    pub(super) thin: Walked,
    /// Two waits, of 60 and 30 seconds, after a start.
    pub(super) two_waits: Walked,
    /// The suite's own document: two refunds and a wait at once.
    pub(super) both: Walked,
    /// A worker's refund that succeeded, as the fixture's case `thin_big` settles its first attempt.
    pub(super) refunded: Settled,
    /// A worker's refund that failed as `shop.busy`, retryable, as the fixture's case `thin_retried` settles its first attempt.
    pub(super) busy: Settled,
    /// The engine's failure of an attempt that was handed out to no worker in time, `attempt.no_worker`.
    pub(super) no_worker: Settled,
    /// The worker that the suite hands an attempt out to, where it hands one out to a worker.
    pub(super) worker: Worker,
    /// The instant from which the suite counts.
    first: Instant,
}

/// A graph that the suite walks, with the event that starts each of its runs.
pub(super) struct Walked {
    /// The checked graph.
    graph: Graph,
    /// The event of its one trigger.
    event: Value,
}

impl Made {
    /// Returns what the suite runs, or none where a text of its own, or of the fixture, is not what it is to be.
    pub(super) fn new() -> Option<Self> {
        let cases = runner::cases();
        let case = |name: &str| cases.iter().find(|case| case.name == name);
        let (thin_big, two_waits) = (case("thin_big")?, case("two_waits")?);
        let busy = case("thin_retried")?.settlement(&Name("refund".to_owned()), NonZeroU32::MIN)?;
        let refunded = thin_big
            .settlement(&Name("refund".to_owned()), NonZeroU32::MIN)?
            .clone();
        let no_worker = runs::Made::new(Failure {
            error: Error {
                error_type: graphs::ErrorType("attempt.no_worker".to_owned()),
                message: "The attempt was handed out to no worker in time.".to_owned(),
                details: None,
            },
            retryable: true,
            retry_after_seconds: None,
        })
        .ok()?;
        Some(Self {
            thin: Walked {
                graph: graph(thin_big.document, thin_big.manifests)?,
                event: thin_big.event.clone(),
            },
            two_waits: Walked {
                graph: graph(two_waits.document, two_waits.manifests)?,
                event: two_waits.event.clone(),
            },
            both: Walked {
                graph: graph(BOTH, thin_big.manifests)?,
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
    pub(super) fn at(&self, day: u64, seconds: u64) -> Instant {
        self.first
            .later_by(Duration::from_secs(day * 86_400 + seconds))
    }
}

/// Returns the graph that the check makes of `document`, beside a lock file of `manifests`; none where it refuses either.
fn graph(document: &str, manifests: &[&str]) -> Option<Graph> {
    let lock = format!(r#"{{"lock": 1, "kinds": [{}]}}"#, manifests.join(", "));
    let lock = check::check_lock_file(&check::parse(&lock, None).ok()?).ok()?;
    check::check(&check::parse(document, None).ok()?, &lock).ok()
}

/// A run as the suite walks it, as a runner would: what its store was asked to record, the occurrences that were taken, the machine's state after the last step, and the record of the last write that the store kept.
#[derive(Clone)]
pub(super) struct Walk<'a> {
    /// The graph that it runs.
    graph: &'a Graph,
    /// Its space.
    pub(super) space: Space,
    /// Its id.
    pub(super) run: RunId,
    /// What the runner saw of its start.
    seen: Seen,
    /// The start that kept it.
    start: KeptStart,
    /// The machine's state after the last step, none before the first.
    state: Option<State>,
    /// The record that the store holds.
    pub(super) record: Record,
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
pub(super) struct Stepped {
    /// The state after it.
    state: State,
    /// The record after it.
    record: Record,
    /// What it asked for.
    commands: Vec<Command>,
}

impl<'a> Walk<'a> {
    /// Returns the run `run` of `walked`'s graph in `space`, started at `at`, with the record that its start writes; none where the machine does not start it.
    pub(super) fn start(walked: &'a Walked, space: &Space, run: &str, at: Instant) -> Option<Self> {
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
    pub(super) const fn kept_start(&self) -> &KeptStart {
        &self.start
    }

    /// Notes that the store recorded `occurrence` for the run at `at`, as its next.
    pub(super) fn recorded(&mut self, occurrence: Occurrence, at: Instant) {
        let number =
            (self.recorded.last()).map_or(NonZeroU64::MIN, |last| last.number.saturating_add(1));
        self.recorded.push(Recorded {
            number,
            at,
            occurrence,
        });
    }

    /// Returns the step that takes the next occurrence, at the instant at which it was recorded, with what it writes; none where none is recorded or the machine does not take it.
    pub(super) fn next_step(&self) -> Option<(StepWrite, Stepped)> {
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
            Some(&self.record),
            self.graph,
            &next.occurrence,
            next.at,
            &step,
            &self.seen,
        );
        let record = self.next_write(&after)?;
        let written = StepWrite {
            taken: next.number,
            writes: writes(&step.commands),
            record,
        };
        let stepped = Stepped {
            state: step.state,
            record: after,
            commands: step.commands,
        };
        Some((written, stepped))
    }

    /// Notes that the store kept `stepped`.
    pub(super) fn took(&mut self, stepped: Stepped) {
        for command in &stepped.commands {
            match command {
                Command::Run(attempt) => self.attempts.push(attempt.clone()),
                Command::SetTimer { key, at } => self.timers.push((key.clone(), *at)),
                Command::Finish { key: _, ended: _ } => {}
            }
        }
        self.state = Some(stepped.state);
        self.record = stepped.record;
        self.taken += 1;
    }

    /// Returns the hand-out of the attempt that the step asked for at `node`, at `at`, to `worker` where one takes it, with the record after it; none where the run has no such attempt or the machine's record does not change.
    pub(super) fn hand_out(
        &self,
        node: &str,
        worker: Option<&Worker>,
        at: Instant,
    ) -> Option<(HandOut, Record)> {
        let key = self.attempt(node)?.key.clone();
        let after = record_handed_out(&self.record, &key, worker, at);
        let hand_out = HandOut::new(key, at, self.next_write(&after)?)?;
        Some((hand_out, after))
    }

    /// Notes that the store kept a hand-out, whose record is `record`.
    pub(super) fn handed_out(&mut self, record: Record) {
        self.record = record;
    }

    /// Returns the write of `after` that is the next after the run's record.
    fn next_write(&self, after: &Record) -> Option<NextWrite> {
        let from = self.record.number;
        NextWrite::after(from, RecordWrite::of(after, Some(from)))
    }

    /// Returns the newest attempt that a step asked for at `node`.
    pub(super) fn attempt(&self, node: &str) -> Option<&Attempt> {
        (self.attempts.iter()).rfind(|attempt| attempt.node.0 == node)
    }

    /// Returns the key of the timer of the wait `node`, as the machine makes it.
    pub(super) fn timer(&self, node: &str) -> TimerKey {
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
    pub(super) fn kept_timer(&self, key: &TimerKey) -> Option<KeptTimer> {
        let (_, at) = (self.timers.iter()).find(|(set, _)| set == key)?;
        Some(KeptTimer {
            space: self.space.clone(),
            run: self.run.clone(),
            key: key.clone(),
            at: *at,
        })
    }

    /// Returns the run as `live` answers it while it is live.
    pub(super) fn live(&self) -> LiveRun {
        LiveRun {
            space: self.space.clone(),
            run: self.run.clone(),
            revision: self.graph.digest().clone(),
            taken: NonZeroU64::new(self.taken),
        }
    }

    /// Returns the run's occurrences as the store holds them while the run is live.
    pub(super) fn occurrences(&self) -> Occurrences {
        Occurrences {
            taken: NonZeroU64::new(self.taken),
            recorded: self.recorded.clone(),
        }
    }

    /// Returns the record as `KeptRuns::parts` gives it whole: its parts in the order of their kinds, then of their places, then of their names.
    pub(super) fn parts(&self) -> kept_runs::KeptParts {
        let mut parts = self.record.parts();
        parts.sort_by(|one, other| {
            (one.kind.as_str(), &one.place, &one.name).cmp(&(
                other.kind.as_str(),
                &other.place,
                &other.name,
            ))
        });
        kept_runs::KeptParts {
            number: self.record.number,
            parts,
        }
    }

    /// Returns the attempt at `node` as the store keeps it, handed out at `handed_out_at`, ended or not, with its text where the run is live.
    pub(super) fn kept_attempt(
        &self,
        node: &str,
        handed_out_at: Option<Instant>,
        ended: Ended,
    ) -> Option<KeptAttempt> {
        let attempt = self.attempt(node)?;
        let (ended, attempt) = match ended {
            Ended::Open => (false, Some(attempt.clone())),
            Ended::Attempt => (true, Some(attempt.clone())),
            Ended::Run => (true, None),
        };
        Some(KeptAttempt {
            run: self.run.clone(),
            handed_out_at,
            ended,
            attempt,
        })
    }

    /// Returns a step that takes `taken` and writes the record as it stands, with no part and no write.
    pub(super) fn idle_step(&self, taken: u64) -> Option<StepWrite> {
        let from = self.record.number;
        let unchanged = RecordWrite {
            number: from,
            parts: Vec::new(),
            ends: false,
        };
        Some(StepWrite {
            taken: NonZeroU64::new(taken)?,
            writes: Vec::new(),
            record: NextWrite::after(from, unchanged)?,
        })
    }

    /// Returns a write of the record past the one that the store holds: the run's own fields again, changed at the next number.
    pub(super) fn past(&self) -> Option<RecordWrite> {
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
pub(super) enum Ended {
    /// It is open.
    Open,
    /// It has ended, and its run is live.
    Attempt,
    /// Its run has ended.
    Run,
}

/// Returns what a step writes for `commands`: an open attempt for each `run`, a timer for each `set_timer`, and nothing for `finish`, which is the record's write.
fn writes(commands: &[Command]) -> Vec<Write> {
    (commands.iter())
        .filter_map(|command| match command {
            Command::Run(attempt) => Some(Write::Attempt(Box::new(attempt.clone()))),
            Command::SetTimer { key, at } => Some(Write::Timer {
                key: key.clone(),
                at: *at,
            }),
            Command::Finish { key: _, ended: _ } => None,
        })
        .collect()
}

/// Returns a step that takes `taken` in place of the occurrence that `step` takes, with its writes and its record's.
pub(super) fn taking(step: &StepWrite, taken: u64) -> Option<StepWrite> {
    Some(StepWrite {
        taken: NonZeroU64::new(taken)?,
        ..step.clone()
    })
}

/// Returns `step` made from the record after the one that it was made from: its number, and each part's `changed`, one greater.
pub(super) fn raised(step: &StepWrite) -> Option<StepWrite> {
    let record = step.record.record();
    let number = record.number.checked_add(1)?;
    let parts = (record.parts.iter())
        .map(|part| {
            Some(PartText {
                changed: part.changed.checked_add(1)?,
                ..part.clone()
            })
        })
        .collect::<Option<_>>()?;
    let write = RecordWrite {
        number,
        parts,
        ends: record.ends,
    };
    Some(StepWrite {
        record: NextWrite::after(step.record.made_from().checked_add(1)?, write)?,
        ..step.clone()
    })
}

/// Returns an attempt's key that no step of the suite asks for.
pub(super) fn unknown_attempt() -> AttemptKey {
    AttemptKey("never-asked-for".to_owned())
}

/// Returns a timer's key that no step of the suite sets.
pub(super) fn unknown_timer() -> TimerKey {
    TimerKey("never-set".to_owned())
}
