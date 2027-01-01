// SPDX-License-Identifier: Apache-2.0
//! [`Task`]: the runner's one task, its queue, and what wakes it.

use std::collections::{BTreeSet, VecDeque};
use std::pin::pin;
use std::sync::Arc;

use access::Space;
use futures_util::future::{Either, select};
use kept_deployments::KeptDeployments;
use kept_live_runs::KeptLiveRuns;
use kept_runs::KeptRuns;
use lru::LruCache;
use runner::Clock;
use runs::{Instant, RunId};
use starting::{CheckedGraphs, Waiters};
use tokio::sync::{mpsc, oneshot};
use tokio::task::yield_now;

use crate::handle::{Asked, Beating, Messaging, Settling, Taking};
use crate::held::HeldTake;
use crate::messages::Messages;
use crate::stepping::Known;
use crate::{RUNS_HELD, TRIED_AGAIN};

/// A run, by its space and its id.
pub(crate) type RunOf = (Space, RunId);

/// The local runner's one task, which writes all that the runner writes: a host spawns [`Task::go_on`] once, and the [`LocalRunner`](crate::LocalRunner)s that [`LocalRunner::new`](crate::LocalRunner::new) gave with it ask it.
pub struct Task<S, D, C> {
    /// What keeps the runs and the live runs.
    pub(crate) store: Arc<S>,
    /// What keeps the deployments, of which a run's revision is read.
    pub(crate) deployments: Arc<D>,
    /// The map of checked graphs.
    pub(crate) graphs: Arc<CheckedGraphs>,
    /// The held `read`s, which a step and a hand-out of their run wake.
    pub(crate) waiters: Arc<Waiters>,
    /// The server's clock.
    pub(crate) clock: Arc<C>,
    /// What the runners ask, in the order asked.
    asked: mpsc::UnboundedReceiver<Asked>,
    /// What the task is to do, in its order: each run in it once.
    pub(crate) work: VecDeque<Work>,
    /// The runs that `work` holds a step of.
    queued: BTreeSet<RunOf>,
    /// What the task holds of each run that it went on with, the least recently gone on with dropped.
    pub(crate) runs: LruCache<RunOf, Known>,
    /// The runs that are set aside (local §7).
    pub(crate) aside: BTreeSet<RunOf>,
    /// The runs that the store did not serve, tried again at `again_at`.
    pub(crate) again: BTreeSet<RunOf>,
    /// When the runs that the store did not serve, and the list of live runs where it was not read, are tried again.
    pub(crate) again_at: Option<Instant>,
    /// Whether the list of live runs was read.
    listed: bool,
    /// The instant at which the next timer is due, as far as the task knows, or at which the timers are read again after a read of them or a firing that was not served: a step lowers it, one that was not served too, since it may have been kept; none where none is set.
    pub(crate) next_timer: Option<Instant>,
    /// The instant at which the next attempt's limit comes, as far as the task knows, or at which the limits are read again after a read of them or a failure's record that was not served: a hand-out and a step's opened attempt lower it, those that were not served too, since they may have been kept, and nothing raises it but a read of the limits; none where none is kept.
    pub(crate) next_limit: Option<Instant>,
    /// Whether a limit that came is not read, or a failure that the engine makes of one is not recorded, at the read of the limits made last: a `take`, a `settle`, a `beat` and a message each read them again first, and are unavailable where this holds after it too.
    pub(crate) limits_owed: bool,
    /// Whether the store could not read back what it holds of the limits since a read of them last answered, which is said once.
    pub(crate) limits_unreadable: bool,
    /// The messages that wait for the step that takes them.
    pub(crate) messages: Messages,
    /// The `take`s that wait for an attempt.
    pub(crate) held: Vec<HeldTake>,
    /// Where to say, once the task is idle, when it next wakes of itself.
    idle: Vec<oneshot::Sender<Option<Instant>>>,
}

/// One thing that the task does, awaited whole.
pub(crate) enum Work {
    /// A step of a run.
    Step(RunOf),
    /// A worker's `take`, with the end of its wait once the task has read it.
    Take(Taking, Option<Instant>),
    /// A worker's `beat`.
    Beat(Beating),
    /// A worker's `settle`.
    Settle(Settling),
    /// A message for a run.
    Message(Messaging),
}

/// What ended the task's wait.
enum Woken {
    /// The queue gave what a runner asked, or none where every runner is dropped.
    Asked(Option<Box<Asked>>),
    /// The instant came.
    Came,
}

impl<S, D, C> Task<S, D, C> {
    /// Returns the task, with nothing done, whose queue is `asked`.
    pub(crate) fn new(
        store: Arc<S>,
        deployments: Arc<D>,
        graphs: Arc<CheckedGraphs>,
        waiters: Arc<Waiters>,
        clock: Arc<C>,
        asked: mpsc::UnboundedReceiver<Asked>,
    ) -> Self {
        Self {
            store,
            deployments,
            graphs,
            waiters,
            clock,
            asked,
            work: VecDeque::new(),
            queued: BTreeSet::new(),
            runs: LruCache::new(RUNS_HELD),
            aside: BTreeSet::new(),
            again: BTreeSet::new(),
            again_at: None,
            listed: false,
            next_timer: None,
            next_limit: None,
            limits_owed: false,
            limits_unreadable: false,
            messages: Messages::default(),
            held: Vec::new(),
            idle: Vec::new(),
        }
    }
}

impl<S, D, C> Task<S, D, C>
where
    S: KeptRuns + KeptLiveRuns,
    D: KeptDeployments,
    C: Clock,
{
    /// Carries out the runs of the store until every [`LocalRunner`](crate::LocalRunner) of the task is dropped and it is idle (local §2 to §6). As it begins, it puts each live run of the store in its queue, settles as failed each attempt whose limit came and fires each timer whose instant came (local §6). Then it does one thing at a time, in the order of its queue, each awaited whole, and gives the thread back to the runtime after each: a settling of the attempts whose limits came, a step of one run, a firing of the timers whose instant came, a `take`, a `beat`, a `settle` or the record of a message. Before it answers a `take`, a `settle` or a `beat` of an instant, and before it records a message of one, it settles as failed each attempt whose limit came at or before it, of a run that is not set aside. Where it has nothing to do, it says so to each [`LocalRunner::idle`](crate::LocalRunner::idle) that waits, and waits on its queue and on the server's clock for the instant at which it next wakes of itself.
    pub async fn go_on(mut self) {
        self.list().await;
        let now = self.clock.now();
        self.next_timer = Some(now);
        self.next_limit = Some(now);
        loop {
            while let Ok(asked) = self.asked.try_recv() {
                self.receive(asked);
            }
            let now = self.clock.now();
            if self.due(now).await {
                yield_now().await;
                continue;
            }
            if let Some(work) = self.work.pop_front() {
                self.carry(work, now).await;
                yield_now().await;
                continue;
            }
            let wake = self.wake();
            for idle in self.idle.drain(..) {
                let _ = idle.send(wake);
            }
            match woken(&mut self.asked, &*self.clock, wake).await {
                Woken::Asked(Some(asked)) => self.receive(*asked),
                Woken::Asked(None) => return,
                Woken::Came => {}
            }
        }
    }

    /// Puts each live run of the store in the queue (local §6); where the store does not serve the list, it is read again at most [`TRIED_AGAIN`] later.
    async fn list(&mut self) {
        match self.store.live().await {
            Ok(live) => {
                self.listed = true;
                for run in live {
                    self.queue((run.space, run.run));
                }
            }
            Err(not_read) => {
                log::warn!(
                    "the live runs of the store are not read ({not_read:?}): they are read again"
                );
                self.listed = false;
                self.try_again_later();
            }
        }
    }

    /// Does what has come by `now`, of the limits, the timers, the runs tried again and the held `take`s, the limits first, and returns whether there was any.
    async fn due(&mut self, now: Instant) -> bool {
        if self.next_limit.is_some_and(|at| at <= now) {
            self.settle_limits(now).await;
            return true;
        }
        if self.next_timer.is_some_and(|at| at <= now) {
            self.fire(now).await;
            return true;
        }
        if self.again_at.is_some_and(|at| at <= now) {
            self.again_at = None;
            if !self.listed {
                self.list().await;
            }
            for run in std::mem::take(&mut self.again) {
                self.queue(run);
            }
            return true;
        }
        self.held_due(now)
    }

    /// Does `work`, at `now`.
    async fn carry(&mut self, work: Work, now: Instant) {
        match work {
            Work::Step(run) => {
                self.queued.remove(&run);
                self.step(run).await;
            }
            Work::Take(taking, until) => self.take(taking, until, now).await,
            Work::Beat(beating) => self.beat(beating, now).await,
            Work::Settle(settling) => self.settle(settling, now).await,
            Work::Message(messaging) => self.message(messaging, now).await,
        }
    }

    /// Returns the instant at which the task next wakes of itself: the earliest of the next timer's, the next attempt's limit, the instant at which a run that the store did not serve is tried again, and each held `take`'s; none where there is none.
    fn wake(&self) -> Option<Instant> {
        let timed = earliest(self.next_timer, self.next_limit);
        earliest(earliest(timed, self.again_at), self.held_wake())
    }
}

impl<S, D, C: Clock> Task<S, D, C> {
    /// Sets the instant at which what the store did not serve is tried again, at most [`TRIED_AGAIN`] from now. The next timer and the next limit stay as they are: a write that was not served and that moves either brings it down where it is made, as it does where it is kept.
    pub(crate) fn try_again_later(&mut self) {
        let at = self.clock.now().later_by(TRIED_AGAIN);
        self.again_at = earliest(self.again_at, Some(at));
    }
}

impl<S, D, C> Task<S, D, C> {
    /// Takes what a runner asked into the queue.
    fn receive(&mut self, asked: Asked) {
        match asked {
            Asked::CarryOut { space, run } => self.queue((space, run)),
            Asked::Take(taking) => self.work.push_back(Work::Take(taking, None)),
            Asked::Beat(beating) => self.work.push_back(Work::Beat(beating)),
            Asked::Settle(settling) => self.work.push_back(Work::Settle(settling)),
            Asked::Message(messaging) => self.work.push_back(Work::Message(messaging)),
            Asked::Idle(reply) => self.idle.push(reply),
        }
    }

    /// Puts a step of `run` at the back of the queue, where the queue holds none and the run is not set aside.
    pub(crate) fn queue(&mut self, run: RunOf) {
        if self.aside.contains(&run) || self.queued.contains(&run) {
            return;
        }
        self.queued.insert(run.clone());
        self.work.push_back(Work::Step(run));
    }
}

/// Returns the earlier of two instants, either where the other is none.
pub(crate) fn earliest(one: Option<Instant>, other: Option<Instant>) -> Option<Instant> {
    match (one, other) {
        (Some(one), Some(other)) => Some(one.min(other)),
        (one, None) => one,
        (None, other) => other,
    }
}

/// Waits for the first of what the queue `asked` gives and the server's clock coming to `wake`, where it is given.
async fn woken(
    asked: &mut mpsc::UnboundedReceiver<Asked>,
    clock: &impl Clock,
    wake: Option<Instant>,
) -> Woken {
    let received = pin!(asked.recv());
    let Some(at) = wake else {
        return Woken::Asked(received.await.map(Box::new));
    };
    let came = pin!(clock.until(at));
    match select(received, came).await {
        Either::Left((asked, _)) => Woken::Asked(asked.map(Box::new)),
        Either::Right(((), _)) => Woken::Came,
    }
}
