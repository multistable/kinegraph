// SPDX-License-Identifier: Apache-2.0
//! A message that the task is handed for a run (local §2): it is recorded as the run's next occurrence, and answered once the step that takes it is kept, with what the machine made of it, or, where this task does not make that step, with why.

use std::collections::{BTreeMap, VecDeque};
use std::num::NonZeroU64;

use kept_deployments::KeptDeployments;
use kept_live_runs::{KeptLiveRuns, NotRecorded, Recorded};
use kept_runs::KeptRuns;
use runner::{Clock, NotAnswered};
use runs::{Instant, MessageReply, Occurrence};
use tokio::sync::oneshot;

use crate::handle::Messaging;
use crate::recording::number_at;
use crate::refused::{Befell, Case};
use crate::task::{RunOf, Task};

/// What a message is answered: what the machine made of it, or why there is no answer.
type Answer = Result<MessageReply, NotAnswered>;

/// The messages that are recorded and wait for the step that takes them, each by its run and the number of its occurrence, with where its answer goes. A run that is among them is in the task's queue, whose next step of it answers each that another server over the store took ([`Messages::taken_elsewhere`]), and then the one that it takes, and each other where it ends the run; and whatever keeps the task from that step is answered by [`Task::befall`], which answers each message of the run too.
#[derive(Debug, Default)]
pub(crate) struct Messages(BTreeMap<RunOf, BTreeMap<NonZeroU64, oneshot::Sender<Answer>>>);

impl Messages {
    /// Answers the message that `run` took as its occurrence `number`, where that is one that waits, with `reply`, what the machine made of it. That the machine gives nothing of a message, which it never does, though the types allow it, is answered as unreadable.
    pub(crate) fn taken(&mut self, run: &RunOf, number: NonZeroU64, reply: Option<MessageReply>) {
        let Some(waiting) = self.0.get_mut(run) else {
            return;
        };
        if let Some(sender) = waiting.remove(&number) {
            let _ = sender.send(reply.ok_or(NotAnswered::Unreadable));
        }
        if waiting.is_empty() {
            self.0.remove(run);
        }
    }

    /// Answers as unavailable each message of `run` that waits and is not among those that the task is to take, where `untaken` are the occurrences of the run that are recorded and not taken, in the order of their numbers: one whose number is lower than the first's, and each where there is none. A run takes its occurrences in that order, so another server over the store took it, and what the machine made of it is not known here.
    pub(crate) fn taken_elsewhere(&mut self, run: &RunOf, untaken: &VecDeque<Recorded>) {
        let Some(waiting) = self.0.get_mut(run) else {
            return;
        };
        let to_take =
            (untaken.front()).map_or_else(BTreeMap::new, |first| waiting.split_off(&first.number));
        for sender in std::mem::replace(waiting, to_take).into_values() {
            let _ = sender.send(Err(NotAnswered::Unavailable));
        }
        if waiting.is_empty() {
            self.0.remove(run);
        }
    }

    /// Answers each message of `run` that waits with `answer`.
    pub(crate) fn answer(&mut self, run: &RunOf, answer: &Answer) {
        for sender in self.0.remove(run).unwrap_or_default().into_values() {
            let _ = sender.send(answer.clone());
        }
    }
}

impl<S, D, C> Task<S, D, C>
where
    S: KeptRuns + KeptLiveRuns,
    D: KeptDeployments,
    C: Clock,
{
    /// Records a message as its run's next occurrence at `now`, and has it wait for the run's step that takes it, or answers it at once, as [`Runner::message`](runner::Runner::message) of a [`LocalRunner`](crate::LocalRunner) says: it is unavailable where the limits stop it, as [`Task::limits_stop`] says; unreadable where its run is set aside; `run_ended` where the store says that the run has ended or that it keeps none, and nothing of it is recorded; and where the store does not serve the record, which it may have kept, or cannot read back what it holds of the run, what [`Task::befall`] makes of that.
    pub(crate) async fn message(&mut self, messaging: Messaging, now: Instant) {
        let Messaging {
            space,
            run,
            message,
            reply,
        } = messaging;
        let run = (space, run);
        let answer = if self.limits_stop(now).await {
            Err(NotAnswered::Unavailable)
        } else if self.aside.contains(&run) {
            Err(NotAnswered::Unreadable)
        } else {
            let recorded = (self.store)
                .record_message(&run.0, &run.1, &message, now)
                .await;
            match recorded {
                Ok(number) => {
                    let waiting = self.messages.0.entry(run.clone()).or_default();
                    waiting.insert(number, reply);
                    self.recorded(run, number_at(number, now, Occurrence::Message(message)));
                    return;
                }
                Err(NotRecorded::NotKept | NotRecorded::Ended) => {
                    self.befall(&run, Befell::Gone);
                    Ok(MessageReply::RunEnded)
                }
                Err(NotRecorded::Unavailable) => Err(self.unanswered(&run, Befell::Unavailable)),
                Err(NotRecorded::Unreadable) => {
                    Err(self.unanswered(&run, Befell::Aside(Case::Unreadable)))
                }
            }
        };
        let _ = reply.send(answer);
    }
}
