// SPDX-License-Identifier: Apache-2.0
//! A run as its program carries it (Temporal runner §3, §4, §6, §8): each signal and each message that it is handed and each occurrence that it takes in turn, the machine's step of it, and that step's commands, issued in their order with the record's write after them.

use std::collections::BTreeMap;
use std::future::poll_fn;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::task::Poll;

use access::Space;
use check::Graph;
use graphs::Digest;
use machine::{Seen, apply, record_after};
use runs::record::{Record, RecordWrite};
use runs::{Command, Instant, JobKey, MessageReply, Occurrence, RunId, State};
use temporalio_sdk::{TimerResult, WorkflowCancellationToken, WorkflowContext};
use tokio::sync::mpsc::UnboundedSender;

use super::asking::{timer, until};
use super::messages::over;
use super::mounts::Mount;
use super::{Handed, Program};
use crate::open::Open;
use crate::untaken::Untaken;
use crate::{ActivityId, Issued, Queues, StepTold, issued};

/// What a run's program takes next: what it was handed, or what ends of what it asked for.
pub(super) enum Arrived {
    /// An occurrence of the run's: an attempt that settled, or a timer that fired.
    Occurrence(Box<Occurrence>),
    /// A signal of a mounted process's program, or a message.
    Handed(Handed),
    /// The program of the mounted process of the job given started.
    Mounted(JobKey),
    /// The timer of the deadline of the mounted process of the job given ended, at its instant or cancelled.
    Deadline(JobKey),
    /// Temporal answered the cancel of a mounted process's program.
    CancelAnswered,
    /// A write of the record, of the number given, was answered as made.
    Written(NonZeroU64),
    /// A write of the record was answered as of a run that the store keeps no more as live: no run of its id, or one whose end was written.
    NotLive,
    /// What ended cannot be taken, for the reason given.
    Untaken(Untaken),
}

/// What a step gives its program beside the commands that it issued.
pub(super) struct Stepped {
    /// Whether the step ended the run.
    pub(super) ends: bool,
    /// What the machine made of the message that the step took; none of any other occurrence.
    pub(super) message: Option<MessageReply>,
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
    /// The program of each mounted process that a step asked for, by its job's key.
    pub(super) mounts: BTreeMap<JobKey, Mount>,
    /// How many starts and cancels of those programs are not answered.
    pub(super) unanswered: usize,
    /// What is open, each taken in the order in which Temporal's library ends it.
    pub(super) open: Open<Arrived>,
}

impl Carried {
    /// Takes `first`, the run's first occurrence, at `now`, and each occurrence after it as Temporal's library hands it, until the run ends and its last write is answered, or a write is answered as of a run that the store keeps no more as live; and then waits for what [`Carried::end`] waits for.
    ///
    /// # Errors
    ///
    /// Why an occurrence cannot be taken.
    pub(super) async fn go_on(&mut self, first: Occurrence, now: Instant) -> Result<(), Untaken> {
        let mut ends = self.take(&first, now)?.ends;
        while !ends {
            match self.next().await {
                Some(Arrived::Occurrence(occurrence)) => {
                    let now = self.now()?;
                    ends = self.take(&occurrence, now)?.ends;
                }
                Some(Arrived::Handed(Handed::Message(sent))) => ends = self.message(&sent)?,
                Some(Arrived::Handed(Handed::Signal(heard))) => {
                    if let Some(occurrence) = self.occurrence_of(&heard) {
                        let now = self.now()?;
                        ends = self.take(&occurrence, now)?.ends;
                    }
                }
                Some(Arrived::Deadline(job)) => {
                    if let Some(settled) = self.past_deadline(&job) {
                        let now = self.now()?;
                        ends = self.take(&settled, now)?.ends;
                        self.cancel(&job);
                    }
                }
                Some(Arrived::Mounted(job)) => self.mounted(&job),
                Some(Arrived::CancelAnswered) => self.answered(),
                Some(Arrived::Written(number)) => self.written(number),
                Some(Arrived::NotLive) => {
                    self.writing = 0;
                    break;
                }
                Some(Arrived::Untaken(why)) => return Err(why),
                None => return Err(Untaken::NothingOpen),
            }
        }
        self.end().await
    }

    /// Waits, once the run takes no occurrence more, until each write of its record is answered, or one is answered as of a run that the store keeps no more as live, and until each start of a mounted process's program is answered, and each cancel of one, those that follow a start's answer among them: Temporal promises neither before it has answered; and until each update that handed it a message is answered, since Temporal gives the answer of none once the program has ended. A message that comes by then is answered as [`over`] does. A start that Temporal refuses is answered too: the server says the refusal, and no program of the run's is there to cancel. A signal changes nothing by then, and one that cannot be read, or that names no job of a mounted process of the run's, is said all the same.
    ///
    /// # Errors
    ///
    /// Why what ends of it cannot be taken.
    async fn end(&mut self) -> Result<(), Untaken> {
        while self.writing > 0 || self.unanswered > 0 || !self.ctx.all_handlers_finished() {
            match self.next().await {
                Some(Arrived::Written(number)) => self.written(number),
                Some(Arrived::NotLive) => self.writing = 0,
                Some(Arrived::Mounted(job)) => self.mounted(&job),
                Some(Arrived::CancelAnswered) => self.answered(),
                Some(Arrived::Untaken(Untaken::NotMounted)) => self.refused(),
                Some(Arrived::Handed(Handed::Message(sent))) => {
                    over(&self.ctx, &self.space, &self.run, &sent);
                }
                Some(Arrived::Handed(Handed::Signal(heard))) => {
                    let _ = self.occurrence_of(&heard);
                }
                Some(Arrived::Occurrence(_) | Arrived::Deadline(_)) => {}
                Some(Arrived::Untaken(why)) => return Err(why),
                None if self.writing > 0 || self.unanswered > 0 => {
                    return Err(Untaken::AnswerLost);
                }
                // The last of its updates was answered as it waited.
                None => return Ok(()),
            }
        }
        Ok(())
    }

    /// Returns what the program takes next: each signal and each message that it was handed, in their order, before what ends of what is open, since Temporal's library hands a program the signals and the updates of a task before the ends of its timers and activities (Temporal runner §3), and two of one task may wake the program once. None where nothing is open, nothing that it was handed waits, and each update is answered: the library gives the answer of one after the program gave it, and polls the program again.
    async fn next(&mut self) -> Option<Arrived> {
        let (ctx, open) = (&self.ctx, &mut self.open);
        poll_fn(|context| {
            if ctx.state(|program| program.handed.is_empty()) {
                return match open.poll_next(context) {
                    Poll::Ready(None) if !ctx.all_handlers_finished() => Poll::Pending,
                    next @ (Poll::Ready(_) | Poll::Pending) => next,
                };
            }
            let handed = ctx.state_mut(|program| program.handed.pop_front());
            Poll::Ready(handed.map(Arrived::Handed))
        })
        .await
    }

    /// Takes the answer of the write numbered `number`, which was made.
    fn written(&mut self, number: NonZeroU64) {
        self.writing = self.writing.saturating_sub(1);
        self.made = self.made.max(number);
    }

    /// Makes the step of `occurrence` at `now`, issues its commands in their order and then the record's write where the step changed the record, and returns whether the step ended the run, and what it made of a message. A timer, the wait of a job before its attempt may start, and the deadline of a mounted process's attempt are each counted from the program's time as Temporal gives it as the step issues it (Temporal runner §3), which is later than `now` for the first step, the start's instant: so a timer ends at its instant, as it would had the start been carried out at once.
    ///
    /// # Errors
    ///
    /// Where the machine refuses the occurrence.
    pub(super) fn take(
        &mut self,
        occurrence: &Occurrence,
        now: Instant,
    ) -> Result<Stepped, Untaken> {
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
                Issued::Mounted(mounted) => {
                    self.mount(&mounted);
                    kept_told(&mut told, command);
                }
                Issued::Timer { key, at } => {
                    let ctx = self.ctx.clone();
                    let options = timer(until(at, at_issue), &WorkflowCancellationToken::new());
                    self.open.push(Box::pin(async move {
                        match ctx.timer(options).await {
                            TimerResult::Fired => {
                                Arrived::Occurrence(Box::new(Occurrence::TimerFired { key }))
                            }
                            TimerResult::Cancelled => Arrived::Untaken(Untaken::TimerCancelled),
                        }
                    }));
                    kept_told(&mut told, command);
                }
                Issued::Cancel(job) => {
                    self.cancel(&job);
                    kept_told(&mut told, command);
                }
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
        Ok(Stepped {
            ends,
            message: step.message,
        })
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
    pub(super) fn now(&self) -> Result<Instant, Untaken> {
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
