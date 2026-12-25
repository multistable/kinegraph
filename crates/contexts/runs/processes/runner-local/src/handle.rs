// SPDX-License-Identifier: Apache-2.0
//! [`LocalRunner`]: the runner through which a start is carried out and a worker's `take`, `beat` and `settle` are answered, which puts each call on the task's queue, and what it asks the task.

use std::future::{Future, ready};
use std::sync::Arc;

use access::Space;
use runner::{Runner, Unavailable};
use runs::{Beat, BeatReply, Instant, RunId, Settle, SettleReply, Take, TakeReply};
use starting::{CheckedGraphs, Waiters};
use tokio::sync::{mpsc, oneshot};

use crate::Task;

/// The local runner, through which a start is carried out and a worker's `take`, `beat` and `settle` are answered: each call puts what it asks on its [`Task`]'s queue as it is made, before its future is first polled, and the task does what each asks in the order asked. It is cloned for each caller, and each clone asks the one task.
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
    /// [`Unavailable`] where no attempt is handed out because the store did not serve the read of the attempts that may be handed out or a hand-out of one; where the limits that came at or before the call's instant are not read, a failure that the engine makes of one is not recorded, or the store cannot read back what it holds of the limits; or where the task has ended.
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

    /// Answers a worker's `settle` in `space` (local §4, worker §3): `unknown` where the store holds no such attempt of the space, or the attempt was never handed out; `ended` where the attempt or its run has ended, as it has where one of its limits came at or before the call's instant and its run is not set aside, whether what was settled passes or not; and otherwise the settlement as the machine judges it ([`machine::settled`]), recorded as the run's next occurrence and answered once it is recorded: `accepted` where it passed, and `violated`, with its violation, where it did not.
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where the attempt's run is set aside, with nothing of the settle recorded, since no limit of such a run is settled until a server starts and tries again; where the store did not serve the call or cannot read back what it holds of the run; where the limits that came at or before the call's instant are not read, a failure that the engine makes of one is not recorded, or the store cannot read back what it holds of the limits; where the run's revision's graph cannot be read; or where the task has ended.
    pub fn settle(
        &self,
        space: &Space,
        settle: &Settle,
    ) -> impl Future<Output = Result<SettleReply, Unavailable>> + Send + use<> {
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
                return Err(Unavailable);
            }
            answer.await.unwrap_or(Err(Unavailable))
        }
    }

    /// Answers a worker's `beat` in `space` (local §4; worker §3, §4): where the attempt is the worker's still, its instant is written and it is answered `go_on`; `unknown` where the store holds no such attempt of the space, or the attempt was never handed out; and `stop` where the attempt has ended, as it has where one of its limits came at or before the beat's instant. A beat moves the instant at which the attempt is lost, and no other limit.
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where the store did not serve the call or cannot read back what it holds of the attempt; where the limits that came at or before the call's instant are not read, a failure that the engine makes of one is not recorded, or the store cannot read back what it holds of the limits; or where the task has ended.
    pub fn beat(
        &self,
        space: &Space,
        beat: &Beat,
    ) -> impl Future<Output = Result<BeatReply, Unavailable>> + Send + use<> {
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
                return Err(Unavailable);
            }
            answer.await.unwrap_or(Err(Unavailable))
        }
    }

    /// Returns a future that ends once the task is idle: its queue is empty, it does nothing, and nothing that it waits for has come. It gives the instant at which the task next wakes of itself, for a timer, an attempt's limit, an attempt that a held `take` asks for, a held `take`'s wait or a run tried again, or none where it waits for its queue alone.
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where the task has ended.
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
    pub(crate) reply: oneshot::Sender<Result<SettleReply, Unavailable>>,
}

/// A worker's `beat`, with where its answer goes.
#[derive(Debug)]
pub(crate) struct Beating {
    /// The worker's space.
    pub(crate) space: Space,
    /// The body.
    pub(crate) body: Beat,
    /// Where the answer goes.
    pub(crate) reply: oneshot::Sender<Result<BeatReply, Unavailable>>,
}
