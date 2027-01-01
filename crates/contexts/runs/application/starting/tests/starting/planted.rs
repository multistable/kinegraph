// SPDX-License-Identifier: Apache-2.0
//! What the tests add to the ports' adapters in memory and to the clock that the test moves, each included by its path: a wrapper of each adapter that counts the calls of each method and plants a fault from a later call on, with the faults that neither adapter gives; a clock that goes on by a millisecond at each `now` and counts them; and a runner that is told how to answer, and keeps each run and each message that it is handed.

use std::collections::{BTreeMap, BTreeSet};
use std::future::{Future, ready};
use std::num::{NonZeroU8, NonZeroU32, NonZeroU64};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use access::Space;
use at_once::at_once;
use graphs::{Digest, WorkflowName};
use kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept as NotDeployed};
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kinegraph_deployments::Kept;
use kinegraph_runner::{Clock, NotAnswered, Runner, Unavailable};
use kinegraph_runs::record::RecordWrite;
use kinegraph_runs::{Instant, Message, MessageReply, RunId, StartKey};
use releases::Workflow;

use crate::moved::MovedClock;
use crate::{keeping_deployments, keeping_runs};

/// Returns what `held` holds. A test that panicked while it held it left nothing half written, so what it left is read as it stands.
fn held<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How many times each method of a port was called, by its name.
#[derive(Debug, Default)]
pub(crate) struct Calls(Mutex<BTreeMap<&'static str, u32>>);

impl Calls {
    /// Counts a call of `method`.
    fn count(&self, method: &'static str) {
        *held(&self.0).entry(method).or_default() += 1;
    }

    /// Returns how many times each method that was called was called, by its name.
    pub(crate) fn counted(&self) -> BTreeMap<&'static str, u32> {
        held(&self.0).clone()
    }

    /// Returns how many times `method` was called.
    pub(crate) fn of(&self, method: &str) -> u32 {
        held(&self.0).get(method).copied().unwrap_or_default()
    }
}

/// A fault that the wrapper of runs' adapter plants, from the call after it is told it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunsFault {
    /// Each read of a record's parts answers this, and the look by key is not touched: what the adapter's own fault of every call answers, given from a later call on, once something is kept.
    Reads(NotRead),
    /// Each read of a record's parts answers that no run of the id is kept, as where the run is gone from its space.
    Gone,
    /// It answers a start as one whose run is not kept, which the port never answers a start.
    StartNoRun,
    /// It answers a start as one whose run ended, which the port never answers a start.
    StartEnded,
    /// It finds no run by a key, and keeps a start as the adapter does, which finds the run that its key names as it keeps it.
    KeyUnfound,
    /// It gives each part's text back as a JSON array, from which no reply is written.
    NoObjects,
}

/// runs' adapter in memory, which counts its calls and plants a fault where it is told one.
pub(crate) struct Runs {
    /// The adapter.
    adapter: keeping_runs::Keeping,
    /// The fault that it plants, where it was told one.
    fault: Mutex<Option<RunsFault>>,
    /// The instant of each start that it was handed, in the order handed.
    starts_at: Mutex<Vec<Instant>>,
    /// How many times each method was called.
    pub(crate) calls: Calls,
}

impl Runs {
    /// Returns the wrapper of `adapter`, with no fault of its own.
    pub(crate) fn over(adapter: keeping_runs::Keeping) -> Self {
        Self {
            adapter,
            fault: Mutex::new(None),
            starts_at: Mutex::new(Vec::new()),
            calls: Calls::default(),
        }
    }

    /// Plants `fault`, from the next call on.
    pub(crate) fn plant(&self, fault: RunsFault) {
        *held(&self.fault) = Some(fault);
    }

    /// Returns whether it plants `fault`.
    fn has(&self, fault: RunsFault) -> bool {
        *held(&self.fault) == Some(fault)
    }

    /// Returns what each read of a record's parts answers, where it plants that.
    fn read_fault(&self) -> Option<Result<Option<KeptParts>, NotRead>> {
        match *held(&self.fault) {
            Some(RunsFault::Reads(not_read)) => Some(Err(not_read)),
            Some(RunsFault::Gone) => Some(Ok(None)),
            Some(
                RunsFault::StartNoRun
                | RunsFault::StartEnded
                | RunsFault::KeyUnfound
                | RunsFault::NoObjects,
            )
            | None => None,
        }
    }

    /// Returns the instant of each start that it was handed, in the order handed.
    pub(crate) fn starts_at(&self) -> Vec<Instant> {
        held(&self.starts_at).clone()
    }
}

impl Default for Runs {
    fn default() -> Self {
        Self::over(keeping_runs::Keeping::default())
    }
}

impl KeptRuns for Runs {
    fn named(
        &self,
        space: &Space,
        workflow: &WorkflowName,
        key: &StartKey,
    ) -> impl Future<Output = Result<Option<RunId>, NotRead>> + Send {
        self.calls.count("named");
        ready(if self.has(RunsFault::KeyUnfound) {
            Ok(None)
        } else {
            at_once(self.adapter.named(space, workflow, key)).unwrap()
        })
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        self.calls.count("start");
        held(&self.starts_at).push(start.at);
        ready(if self.has(RunsFault::StartNoRun) {
            Err(NotKept::NoRun)
        } else if self.has(RunsFault::StartEnded) {
            Err(NotKept::Ended)
        } else {
            at_once(self.adapter.start(space, start)).unwrap()
        })
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, NotRead>> + Send {
        self.calls.count("parts");
        ready(self.read_fault().unwrap_or_else(|| {
            let mut kept = at_once(self.adapter.parts(space, run, after)).unwrap();
            if self.has(RunsFault::NoObjects)
                && let Ok(Some(kept)) = &mut kept
            {
                for part in &mut kept.parts {
                    part.text = format!("[{}]", part.text);
                }
            }
            kept
        }))
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        self.calls.count("write");
        ready(at_once(self.adapter.write(space, run, write)).unwrap())
    }
}

/// A fault that the wrapper of the deployments' adapter plants, from the call after it is told it; neither is one that the adapter gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeploymentsFault {
    /// It answers that it is unavailable when a revision's texts are asked for, and reads a live revision as the adapter does.
    RevisionsUnavailable,
    /// It answers each workflow's live revision by a digest under which no revision is kept.
    LiveUnkept,
    /// It gives each revision's document back as a text that is no JSON.
    NotJson,
}

/// The deployments' adapter in memory, which counts its calls and plants a fault where it is told one.
pub(crate) struct Deployments {
    /// The adapter.
    adapter: keeping_deployments::Keeping,
    /// The fault that it plants, where it was told one.
    fault: Mutex<Option<DeploymentsFault>>,
    /// How many times each method was called.
    pub(crate) calls: Calls,
}

impl Deployments {
    /// Returns the wrapper of `adapter`, with no fault of its own.
    pub(crate) fn over(adapter: keeping_deployments::Keeping) -> Self {
        Self {
            adapter,
            fault: Mutex::new(None),
            calls: Calls::default(),
        }
    }

    /// Plants `fault`, from the next call on.
    pub(crate) fn plant(&self, fault: DeploymentsFault) {
        *held(&self.fault) = Some(fault);
    }

    /// Plants no fault, from the next call on.
    pub(crate) fn heal(&self) {
        *held(&self.fault) = None;
    }

    /// Returns whether it plants `fault`.
    fn has(&self, fault: DeploymentsFault) -> bool {
        *held(&self.fault) == Some(fault)
    }

    /// Keeps in `space`, through the adapter and uncounted, a deployment over the space's last that makes `revisions` live, as they are and unchecked.
    pub(crate) fn deploy(&self, space: &Space, revisions: &[Kept]) {
        self.adapter.deploy(space, revisions);
    }
}

impl Default for Deployments {
    fn default() -> Self {
        Self::over(keeping_deployments::Keeping::default())
    }
}

impl KeptDeployments for Deployments {
    fn live(
        &self,
        space: &Space,
    ) -> impl Future<Output = Result<LiveKept, kept_deployments::NotRead>> + Send {
        self.calls.count("live");
        ready(at_once(self.adapter.live(space)).unwrap())
    }

    fn revisions(
        &self,
        space: &Space,
        asked: &BTreeSet<(WorkflowName, Digest)>,
    ) -> impl Future<Output = Result<Vec<Kept>, kept_deployments::NotRead>> + Send {
        self.calls.count("revisions");
        ready(if self.has(DeploymentsFault::RevisionsUnavailable) {
            Err(kept_deployments::NotRead::Unavailable)
        } else {
            let mut kept = at_once(self.adapter.revisions(space, asked)).unwrap();
            if self.has(DeploymentsFault::NotJson)
                && let Ok(kept) = &mut kept
            {
                for revision in kept {
                    revision.document = format!("not JSON {}", revision.document);
                }
            }
            kept
        })
    }

    fn workflows(
        &self,
        space: &Space,
        after: Option<&WorkflowName>,
        limit: NonZeroU8,
    ) -> impl Future<Output = Result<Vec<Workflow>, kept_deployments::NotRead>> + Send {
        self.calls.count("workflows");
        ready(at_once(self.adapter.workflows(space, after, limit)).unwrap())
    }

    fn live_of(
        &self,
        space: &Space,
        workflow: &WorkflowName,
    ) -> impl Future<Output = Result<Option<Digest>, kept_deployments::NotRead>> + Send {
        self.calls.count("live_of");
        ready(if self.has(DeploymentsFault::LiveUnkept) {
            Ok(Some(check::digest(&serde_json::json!("kept nowhere"))))
        } else {
            at_once(self.adapter.live_of(space, workflow)).unwrap()
        })
    }

    fn keep(
        &self,
        space: &Space,
        deployment: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotDeployed>> + Send {
        self.calls.count("keep");
        ready(at_once(self.adapter.keep(space, deployment)).unwrap())
    }

    fn deployment(
        &self,
        space: &Space,
        number: NonZeroU32,
    ) -> impl Future<Output = Result<Option<releases::Deployment>, kept_deployments::NotRead>> + Send
    {
        self.calls.count("deployment");
        ready(at_once(self.adapter.deployment(space, number)).unwrap())
    }
}

/// The clock that the test moves, which goes on by a millisecond after each `now` that it answers, so that two reads of it give two instants, and counts them.
pub(crate) struct Ticking {
    /// The clock.
    pub(crate) moved: MovedClock,
    /// How many times `now` was asked.
    nows: Mutex<u32>,
}

impl Ticking {
    /// Returns the clock at `at`.
    pub(crate) const fn new(at: Instant) -> Self {
        Self {
            moved: MovedClock::new(at),
            nows: Mutex::new(0),
        }
    }

    /// Returns how many times `now` was asked.
    pub(crate) fn nows(&self) -> u32 {
        *held(&self.nows)
    }
}

impl Clock for Ticking {
    fn now(&self) -> Instant {
        *held(&self.nows) += 1;
        let now = self.moved.now();
        self.moved.move_to(now.later_by(Duration::from_millis(1)));
        now
    }

    fn until(&self, at: Instant) -> impl Future<Output = ()> + Send {
        self.moved.until(at)
    }
}

/// A runner that is told how to answer, and keeps each run that it is asked to carry out and each message that it is handed.
#[derive(Debug, Default)]
pub(crate) struct Told {
    /// Whether it answers that it did not reach what it carries runs on.
    unavailable: Mutex<bool>,
    /// Each run that it was asked to carry out, with its space, in the order asked.
    carried: Mutex<Vec<(Space, RunId)>>,
    /// What it answers each message, where it was told: it was not served until it is.
    reply: Mutex<Option<Result<MessageReply, NotAnswered>>>,
    /// Each message that it was handed, with its run and the run's space, in the order handed.
    messages: Mutex<Vec<(Space, RunId, Message)>>,
}

impl Told {
    /// Tells it to answer that it did not reach what it carries runs on, from the next call on.
    pub(crate) fn unavailable(&self) {
        *held(&self.unavailable) = true;
    }

    /// Returns each run that it was asked to carry out, with its space, in the order asked.
    pub(crate) fn carried(&self) -> Vec<(Space, RunId)> {
        held(&self.carried).clone()
    }

    /// Tells it to answer each message with `reply`, from the next one on.
    pub(crate) fn replies(&self, reply: Result<MessageReply, NotAnswered>) {
        *held(&self.reply) = Some(reply);
    }

    /// Returns each message that it was handed, with its run and the run's space, in the order handed.
    pub(crate) fn messages(&self) -> Vec<(Space, RunId, Message)> {
        held(&self.messages).clone()
    }
}

impl Runner for Told {
    fn carry_out(
        &self,
        space: &Space,
        run: &RunId,
    ) -> impl Future<Output = Result<(), Unavailable>> + Send {
        held(&self.carried).push((space.clone(), run.clone()));
        ready(if *held(&self.unavailable) {
            Err(Unavailable)
        } else {
            Ok(())
        })
    }

    fn message(
        &self,
        space: &Space,
        run: &RunId,
        message: Message,
    ) -> impl Future<Output = Result<MessageReply, NotAnswered>> + Send {
        held(&self.messages).push((space.clone(), run.clone(), message));
        ready(
            held(&self.reply)
                .clone()
                .unwrap_or(Err(NotAnswered::Unavailable)),
        )
    }
}
