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

/// Returns the first signal or message that the program `ctx` was handed and has not taken, which it then has, or none where none waits.
fn handed(ctx: &WorkflowContext<Program>) -> Option<Arrived> {
    // Asked first, since Temporal's library polls the program again after each change of its state.
    if ctx.state(|program| program.handed.is_empty()) {
        return None;
    }
    let first = ctx.state_mut(|program| program.handed.pop_front());
    first.map(Arrived::Handed)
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

    /// Takes, once the run takes no occurrence more, what comes until the program waits for nothing more, as [`Carried::left`] says. A message that comes by then is answered as [`over`] does. A start that Temporal refuses is answered too: the server says the refusal, and no program of the run's is there to cancel. A signal changes nothing by then, and one that cannot be read, or that names no job of a mounted process of the run's, is said all the same.
    ///
    /// # Errors
    ///
    /// Why what ends of it cannot be taken.
    async fn end(&mut self) -> Result<(), Untaken> {
        while let Some(arrived) = self.left().await? {
            match arrived {
                Arrived::Written(number) => self.written(number),
                Arrived::NotLive => self.writing = 0,
                Arrived::Mounted(job) => self.mounted(&job),
                Arrived::CancelAnswered => self.answered(),
                Arrived::Untaken(Untaken::NotMounted) => self.refused(),
                Arrived::Handed(Handed::Message(sent)) => {
                    over(&self.ctx, &self.space, &self.run, &sent);
                }
                Arrived::Handed(Handed::Signal(heard)) => {
                    let _ = self.occurrence_of(&heard);
                }
                Arrived::Occurrence(_) | Arrived::Deadline(_) => {}
                Arrived::Untaken(why) => return Err(why),
            }
        }
        Ok(())
    }

    /// Returns what the program takes next while its run goes on: each signal and each message that it was handed, in their order, before what ends of what is open, since Temporal's library hands a program the signals and the updates of a task before the ends of its timers and activities (Temporal runner §3), and two of one task may wake the program once. None where nothing that it was handed waits and nothing is open.
    async fn next(&mut self) -> Option<Arrived> {
        let (ctx, open) = (&self.ctx, &mut self.open);
        poll_fn(|context| match handed(ctx) {
            Some(handed) => Poll::Ready(Some(handed)),
            None => open.poll_next(context),
        })
        .await
    }

    /// Returns what the program takes next once its run takes nothing more, in the order of [`Carried::next`], and none as soon as the program waits for nothing more, whatever is open by then, a timer among it. It waits for the answer to each write of the record, or for one that says that the store keeps the run no more as live; for the answer to each start of a mounted process's program, and to each cancel of one, those that follow a start's answer among them: Temporal promises neither before it has answered; and for the answer to each update that handed it a message, since Temporal gives the answer of none once the program has ended. Temporal's library gives an update's answer after the program gave it, and then polls the program again, so each poll looks whether the last was given.
    ///
    /// # Errors
    ///
    /// [`Untaken::AnswerLost`] where nothing is open that gives an answer that it waits for.
    async fn left(&mut self) -> Result<Option<Arrived>, Untaken> {
        let answered = self.writing == 0 && self.unanswered == 0;
        let (ctx, open) = (&self.ctx, &mut self.open);
        poll_fn(|context| {
            if let Some(handed) = handed(ctx) {
                return Poll::Ready(Ok(Some(handed)));
            }
            if answered && ctx.all_handlers_finished() {
                return Poll::Ready(Ok(None));
            }
            match open.poll_next(context) {
                Poll::Ready(Some(arrived)) => Poll::Ready(Ok(Some(arrived))),
                Poll::Ready(None) if !answered => Poll::Ready(Err(Untaken::AnswerLost)),
                Poll::Ready(None) | Poll::Pending => Poll::Pending,
            }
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
