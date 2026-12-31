// SPDX-License-Identifier: Apache-2.0
//! A run as its program carries it (Temporal runner §3, §4, §8): each occurrence that it takes in turn, the machine's step of it, and that step's commands, issued in their order with the record's write after them.

use std::future::ready;
use std::num::NonZeroU64;
use std::sync::Arc;

use access::Space;
use check::Graph;
use graphs::Digest;
use machine::{Seen, apply, record_after};
use runs::record::{Record, RecordWrite};
use runs::{Command, Instant, Occurrence, RunId, State};
use temporalio_sdk::{TimerResult, WorkflowContext};
use tokio::sync::mpsc::UnboundedSender;

use super::Program;
use super::asking::{timer, until};
use crate::open::Open;
use crate::untaken::Untaken;
use crate::{ActivityId, Issued, Queues, StepTold, issued};

/// What ends of what the program asked for.
pub(super) enum Arrived {
    /// An occurrence of the run's: an attempt that settled, or a timer that fired.
    Occurrence(Box<Occurrence>),
    /// A write of the record, of the number given, was answered as made.
    Written(NonZeroU64),
    /// A write of the record was answered as of a run that the store keeps no more as live: no run of its id, or one whose end was written.
    NotLive,
    /// What ended cannot be taken, for the reason given.
    Untaken(Untaken),
}

/// A run that its program carries.
pub(super) struct Carried {
    /// The program's context.
    pub(super) ctx: WorkflowContext<Program>,
    /// The run's space.
    pub(super) space: Space,
    /// The run's id.
    pub(super) run: RunId,
    /// The checked graph of the run's revision.
    pub(super) graph: Arc<Graph>,
    /// The revision's digest.
    pub(super) revision: Digest,
    /// What the runner saw of the start.
    pub(super) seen: Seen,
    /// The queues on which the jobs go.
    pub(super) queues: Queues,
    /// Where it tells each step that it makes, where it is watched.
    pub(super) watcher: Option<UnboundedSender<StepTold>>,
    /// The run's state, none before its first step.
    pub(super) state: Option<State>,
    /// The run's record after its last step.
    pub(super) record: Record,
    /// The number of the last write of the record that is known to be made.
    pub(super) made: NonZeroU64,
    /// How many steps were made.
    pub(super) steps: u64,
    /// How many writes of the record are not answered.
    pub(super) writing: usize,
    /// What is open, each taken in the order in which Temporal's library ends it.
    pub(super) open: Open<Arrived>,
}

impl Carried {
    /// Takes `first`, the run's first occurrence, at `now`, and each occurrence after it as Temporal's library ends what it waits on, until the run ends and its last write is answered, or a write is answered as of a run that the store keeps no more as live.
    ///
    /// # Errors
    ///
    /// Why an occurrence cannot be taken.
    pub(super) async fn go_on(&mut self, first: Occurrence, now: Instant) -> Result<(), Untaken> {
        let mut ends = self.take(&first, now)?;
        while !ends {
            match self.open.next().await {
                Some(Arrived::Occurrence(occurrence)) => {
                    let occurrence = *occurrence;
                    let now = self.now()?;
                    ends = self.take(&occurrence, now)?;
                }
                Some(Arrived::Written(number)) => self.written(number),
                Some(Arrived::NotLive) => return Ok(()),
                Some(Arrived::Untaken(why)) => return Err(why),
                None => return Err(Untaken::NothingOpen),
            }
        }
        while self.writing > 0 {
            match self.open.next().await {
                Some(Arrived::Written(number)) => self.written(number),
                Some(Arrived::NotLive) => return Ok(()),
                Some(Arrived::Occurrence(_)) => {}
                Some(Arrived::Untaken(why)) => return Err(why),
                None => return Err(Untaken::WriteLost),
            }
        }
        Ok(())
    }

    /// Takes the answer of the write numbered `number`, which was made.
    fn written(&mut self, number: NonZeroU64) {
        self.writing = self.writing.saturating_sub(1);
        self.made = self.made.max(number);
    }

    /// Makes the step of `occurrence` at `now`, issues its commands in their order and then the record's write where the step changed the record, and returns whether the step ended the run. A timer, and the wait of a job before its attempt may start, is counted from the program's time as Temporal gives it as the step issues it (Temporal runner §3), which is later than `now` for the first step, the start's instant: so a timer ends at its instant, as it would had the start been carried out at once.
    ///
    /// # Errors
    ///
    /// Where the machine refuses the occurrence.
    fn take(&mut self, occurrence: &Occurrence, now: Instant) -> Result<bool, Untaken> {
        let state = self.state.as_ref();
        let step = apply(&self.graph, &self.revision, state, occurrence, now)
            .map_err(|_| Untaken::Refused)?;
        self.steps = self.steps.saturating_add(1);
        let after = record_after(
            &self.record,
            &self.graph,
            occurrence,
            now,
            &step,
            &self.seen,
        );
        let at_issue = self.now()?;
        let mut ends = false;
        let mut told = (self.watcher.as_ref()).map(|_| Vec::with_capacity(step.commands.len()));
        for command in &step.commands {
            match issued(command, &self.graph, &self.space, &self.run, &self.queues) {
                Issued::Activity(activity) => {
                    self.job(&activity, command, at_issue);
                    kept_told(&mut told, command);
                }
                Issued::Settled(settled) => {
                    (self.open).push(Box::pin(ready(Arrived::Occurrence(settled))));
                    kept_told(&mut told, command);
                }
                Issued::Timer { key, at } => {
                    let ctx = self.ctx.clone();
                    self.open.push(Box::pin(async move {
                        match ctx.timer(timer(until(at, at_issue))).await {
                            TimerResult::Fired => {
                                Arrived::Occurrence(Box::new(Occurrence::TimerFired { key }))
                            }
                            TimerResult::Cancelled => Arrived::Untaken(Untaken::TimerCancelled),
                        }
                    }));
                    kept_told(&mut told, command);
                }
                Issued::Nothing => kept_told(&mut told, command),
                Issued::End => {
                    ends = true;
                    kept_told(&mut told, command);
                }
            }
        }
        if let Some(told) = told {
            self.tell(told);
        }
        if after.number != self.record.number {
            let step_number = NonZeroU64::new(self.steps).unwrap_or(NonZeroU64::MIN);
            let id = ActivityId::record_write(step_number, &step.commands);
            self.write(&RecordWrite::of(&after, Some(self.made)), &id);
        }
        self.record = after;
        self.state = Some(step.state);
        Ok(ends)
    }

    /// Tells the watcher, where the program has one, the step just made, whose commands were issued as `commands` are.
    fn tell(&self, commands: Vec<Command>) {
        let (Some(watcher), Some(step)) = (&self.watcher, NonZeroU64::new(self.steps)) else {
            return;
        };
        let told = StepTold {
            space: self.space.clone(),
            run: self.run.clone(),
            step,
            commands,
        };
        // A watcher that has gone changes nothing of the run.
        let _ = watcher.send(told);
    }

    /// Returns the program's time, as Temporal gives it as the program takes an occurrence (Temporal runner §3).
    ///
    /// # Errors
    ///
    /// Where Temporal gives none.
    fn now(&self) -> Result<Instant, Untaken> {
        let time = self.ctx.workflow_time();
        time.map(Instant::of).ok_or(Untaken::NoTime)
    }
}

/// Keeps `command`, which its arm of the issue loop has just issued, among what the step's watcher is told, where the program has one (`told`), so the watcher is told the commands in the order in which the loop issued them.
fn kept_told(told: &mut Option<Vec<Command>>, command: &Command) {
    if let Some(told) = told {
        told.push(command.clone());
    }
}
