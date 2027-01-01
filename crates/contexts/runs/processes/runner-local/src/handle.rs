// SPDX-License-Identifier: Apache-2.0
//! [`LocalRunner`]: the runner through which a start is carried out, a run is handed a message, and a worker's `take`, `beat` and `settle` are answered, which puts each call on the task's queue, and what it asks the task.

use std::future::{Future, ready};
use std::sync::Arc;

use access::Space;
use runner::{NotAnswered, Runner, Unavailable};
use runs::{
    Beat, BeatReply, Instant, Message, MessageReply, RunId, Settle, SettleReply, Take, TakeReply,
};
use starting::{CheckedGraphs, Waiters};
use tokio::sync::{mpsc, oneshot};

use crate::Task;

/// The local runner, through which a start is carried out, a run is handed a message, and a worker's `take`, `beat` and `settle` are answered: each call puts what it asks on its [`Task`]'s queue as it is made, before its future is first polled, and the task does what each asks in the order asked. It is cloned for each caller, and each clone asks the one task.
#[derive(Clone, Debug)]
pub struct LocalRunner {
    /// The task's queue.
    asked: mpsc::UnboundedSender<Asked>,
}

impl LocalRunner {
    /// Returns the runner and its task, which carries out the runs of `store` (local §1): `deployments` keeps the revisions that the runs run, `graphs` is the map of checked graphs that a start reads too, `waiters` the held `read`s that a step or a hand-out of their run wakes, and `clock` the server's clock. A host spawns the task once.
    #[must_use]
    pub fn new<S, D, C>(
        store: Arc<S>,
        deployments: Arc<D>,
        graphs: Arc<CheckedGraphs>,
        waiters: Arc<Waiters>,
        clock: Arc<C>,
    ) -> (Self, Task<S, D, C>) {
        let (asked, queue) = mpsc::unbounded_channel();
        let task = Task::new(store, deployments, graphs, waiters, clock, queue);
        (Self { asked }, task)
    }

    /// Answers a worker's `take` in `space` (local §4, worker §3): the attempts that it is handed, at once where one may be, and otherwise once a step opens one of its kinds or the instant comes at which one may start, or once its `wait_seconds` are up, with none. Each is handed out to the worker that the body names, with the instant, in one transaction with the run's record, before the reply is given. The attempts of a run that is set aside take no place in it. An attempt whose wait came at or before the call's instant is handed to no worker: the engine has settled it as failed. An attempt that its run's record does not hold as waiting is handed to no worker, and its run is set aside (local §7).
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where no attempt is handed out because the store did not serve a hand-out, or the read of the attempts that may be handed out is not answered, whatever the cause; where the limits that came at or before the call's instant are not read, whatever the cause, or a failure that the engine makes of one is not recorded; or where the task has ended. The worker asks again. A run's record that cannot be read, or that does not agree with what the store keeps of the run's attempts, and a hand-out that the store cannot read back, set the run aside and do not stop the call (local §7); a part of a record that this build cannot read is a record that cannot be read.
    pub fn take(
        &self,
        space: &Space,
        take: &Take,
    ) -> impl Future<Output = Result<TakeReply, Unavailable>> + Send + use<> {
        let (reply, answer) = oneshot::channel();
        let sent = (self.asked)
            .send(Asked::Take(Taking {
                space: space.clone(),
                body: take.clone(),
                reply,
            }))
            .is_ok();
        async move {
            if !sent {
                return Err(Unavailable);
            }
            answer.await.unwrap_or(Err(Unavailable))
        }
    }

    /// Answers a worker's `settle` in `space` (local §4, worker §3), in these steps, each answering where it stops, and nothing of the settle recorded where one stops, but where the store does not serve the record of the settlement (step 8), which may then be recorded: the call asked again answers `ended` where it was:
    ///
    /// 1. it is not answered while the limits that came at or before its instant are not settled, as the crate's head says;
    /// 2. the attempt is read: `unknown` where the store holds no such attempt of the space;
    /// 3. where the attempt's run is set aside, it is not answered, since no limit of such a run is settled until a server starts and tries again;
    /// 4. `unknown` where the attempt was never handed out;
    /// 5. `ended` where the attempt has ended, as it has where one of its limits came at or before the call's instant;
    /// 6. the run's record is read: `ended` where the run has ended or is not kept;
    /// 7. the run's revision's checked graph is read;
    /// 8. the settlement is judged by the machine ([`machine::settled`]) against that graph, whether it passes or not, and what that gives is recorded as the run's next occurrence and answered once it is recorded: `accepted` where it passed, `violated`, with its violation, where it did not, and `unknown` or `ended` where the store answers the attempt so as it records.
    ///
    /// # Errors
    ///
    /// [`NotAnswered::Unavailable`] where the limits that came at or before the call's instant are not read, whatever the cause, or a failure that the engine makes of one is not recorded (step 1); where the store did not serve the read of the attempt (2), of the run's record (6) or the record of the settlement (8); where what keeps the deployments did not serve the read of the run's revision (7); or where the task has ended.
    ///
    /// [`NotAnswered::Unreadable`] where the store cannot read back what it holds of the attempt (2); where the attempt's run is set aside (3); where this call sets it aside: the store cannot read back the run's record, or the record holds a part that this build cannot read (6), what keeps the deployments cannot read back the run's revision, it is kept nowhere, is not the revision that it was kept as, or this build's check refuses it (7), or the store cannot read back what it holds of the run as it records the settlement (8); and where the machine judges a violation that holds none, which it never does (8). It is answered the same until a server starts or what the store holds is mended. A start of a revision that this build's check refuses is unavailable ([`NotStarted::Unavailable`](starting::NotStarted::Unavailable)), where a `settle` of a run of it is unreadable, since the run stays set aside until a server starts.
    pub fn settle(
        &self,
        space: &Space,
        settle: &Settle,
    ) -> impl Future<Output = Result<SettleReply, NotAnswered>> + Send + use<> {
        let (reply, answer) = oneshot::channel();
        let sent = (self.asked)
            .send(Asked::Settle(Settling {
                space: space.clone(),
                body: settle.clone(),
                reply,
            }))
            .is_ok();
        async move {
            if !sent {
                return Err(NotAnswered::Unavailable);
            }
            answer.await.unwrap_or(Err(NotAnswered::Unavailable))
        }
    }

    /// Answers a worker's `beat` in `space` (local §4; worker §3, §4): where the attempt is the worker's still, its instant is written and it is answered `go_on`; `unknown` where the store holds no such attempt of the space, or the attempt was never handed out; and `stop` where the attempt has ended, as it has where one of its limits came at or before the beat's instant. A beat moves the instant at which the attempt is lost, and no other limit.
    ///
    /// # Errors
    ///
    /// [`NotAnswered::Unavailable`] where the store did not serve the call; where the limits that came at or before the call's instant are not read, whatever the cause, or a failure that the engine makes of one is not recorded; or where the task has ended. [`NotAnswered::Unreadable`] where the store cannot read back what it holds of the attempt.
    pub fn beat(
        &self,
        space: &Space,
        beat: &Beat,
    ) -> impl Future<Output = Result<BeatReply, NotAnswered>> + Send + use<> {
        let (reply, answer) = oneshot::channel();
        let sent = (self.asked)
            .send(Asked::Beat(Beating {
                space: space.clone(),
                body: beat.clone(),
                reply,
            }))
            .is_ok();
        async move {
            if !sent {
                return Err(NotAnswered::Unavailable);
            }
            answer.await.unwrap_or(Err(NotAnswered::Unavailable))
        }
    }

    /// Returns a future that ends once the task is idle: its queue is empty, it does nothing, and nothing that it waits for has come. It gives the instant at which the task next wakes of itself, for a timer, an attempt's limit, an attempt that a held `take` asks for, a held `take`'s wait or a run tried again, or none where it waits for its queue alone.
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where the task has ended, and there is nothing more to wait for.
    pub fn idle(
        &self,
    ) -> impl Future<Output = Result<Option<Instant>, Unavailable>> + Send + use<> {
        let (reply, answer) = oneshot::channel();
        let sent = self.asked.send(Asked::Idle(reply)).is_ok();
        async move {
            if !sent {
                return Err(Unavailable);
            }
            answer.await.map_err(|_| Unavailable)
        }
    }
}

impl Runner for LocalRunner {
    /// Puts the run `run` of `space` on the task's queue, where it goes on from its `started`, which the start recorded (local §2).
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where the task has ended. The start stays written, and the next server's task goes on with the run as it starts (local §6).
    fn carry_out(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<(), Unavailable>> + Send {
        let asked = Asked::CarryOut {
            space: space.clone(),
            run: run.clone(),
        };
        ready(self.asked.send(asked).map_err(|_| Unavailable))
    }

    /// Hands the run `run` of `space` the message `message` (local §2): the task records it as the run's next occurrence, at the server's clock, after each limit that came at or before that instant and then each timer that did and that the store serves, makes the run's steps in the order of its occurrences, and answers once the step that took the message is kept, with what the machine made of it. A timer whose read or whose firing the store did not serve fires late, and a message may go before it; where the limits are not read, nothing of the message is recorded, as below. A message of a run that has ended, before it is recorded or by a step of the task before its own, is answered `run_ended`.
    ///
    /// # Errors
    ///
    /// [`NotAnswered::Unavailable`] where the limits that came at or before the call's instant are not read, whatever the cause, or a failure that the engine makes of one is not recorded, and nothing of the message is recorded; where the store did not serve the record of the message, which it may have kept; where, before the step that takes the message is made, the store, or what keeps the deployments, did not serve a read or a write of the run, or the store held another record of it than the task, so that the run is read again; where, before the task makes that step, another server over the store took the message, or ended the run; or where the task has ended.
    ///
    /// [`NotAnswered::Unreadable`] where the run is set aside, and nothing of the message is recorded; where this call sets it aside, since the store cannot read back what it holds of the run as it records the message; and where the run is set aside before the step that takes the message is made, whatever set it aside (local §7).
    ///
    /// Of a message that was recorded and has no answer, and that no other server took, the task makes the step once it reads the run again, and the next server's task where the run is set aside or the task has ended (local §6, §7); so the same message sent again is answered `duplicate` where the first was admitted and the run has not ended.
    fn message(
        &self,
        space: &Space,
        run: &RunId,
        message: Message,
    ) -> impl Future<Output = Result<MessageReply, NotAnswered>> + Send {
        let (reply, answer) = oneshot::channel();
        let sent = (self.asked)
            .send(Asked::Message(Messaging {
                space: space.clone(),
                run: run.clone(),
                message,
                reply,
            }))
            .is_ok();
        async move {
            if !sent {
                return Err(NotAnswered::Unavailable);
            }
            answer.await.unwrap_or(Err(NotAnswered::Unavailable))
        }
    }
}

/// What a [`LocalRunner`] asks of its task.
#[derive(Debug)]
pub(crate) enum Asked {
    /// That the run `run` of `space` goes on.
    CarryOut {
        /// The run's space.
        space: Space,
        /// The run.
        run: RunId,
    },
    /// A worker's `take`.
    Take(Taking),
    /// A worker's `beat`.
    Beat(Beating),
    /// A worker's `settle`.
    Settle(Settling),
    /// A message for a run.
    Message(Messaging),
    /// That it says, once it is idle, when it next wakes of itself.
    Idle(oneshot::Sender<Option<Instant>>),
}

/// A worker's `take`, with where its answer goes.
#[derive(Debug)]
pub(crate) struct Taking {
    /// The worker's space.
    pub(crate) space: Space,
    /// The body.
    pub(crate) body: Take,
    /// Where the answer goes.
    pub(crate) reply: oneshot::Sender<Result<TakeReply, Unavailable>>,
}

/// A worker's `settle`, with where its answer goes.
#[derive(Debug)]
pub(crate) struct Settling {
    /// The worker's space.
    pub(crate) space: Space,
    /// The body.
    pub(crate) body: Settle,
    /// Where the answer goes.
    pub(crate) reply: oneshot::Sender<Result<SettleReply, NotAnswered>>,
}

/// A worker's `beat`, with where its answer goes.
#[derive(Debug)]
pub(crate) struct Beating {
    /// The worker's space.
    pub(crate) space: Space,
    /// The body.
    pub(crate) body: Beat,
    /// Where the answer goes.
    pub(crate) reply: oneshot::Sender<Result<BeatReply, NotAnswered>>,
}

/// A message for a run, with where its answer goes.
#[derive(Debug)]
pub(crate) struct Messaging {
    /// The run's space.
    pub(crate) space: Space,
    /// The run.
    pub(crate) run: RunId,
    /// The message.
    pub(crate) message: Message,
    /// Where the answer goes.
    pub(crate) reply: oneshot::Sender<Result<MessageReply, NotAnswered>>,
}
