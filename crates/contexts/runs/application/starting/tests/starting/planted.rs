// SPDX-License-Identifier: Apache-2.0
//! What the use cases are run over: runs' and releases' tables in a SQLite database in memory, each in a thin wrapper that can be told one fault and counts the calls of each method, and a runner that can be told to answer that it did not reach what it carries runs on.

use std::collections::{BTreeMap, BTreeSet};
use std::future::{Future, ready};
use std::num::{NonZeroU8, NonZeroU32, NonZeroU64};
use std::sync::{Mutex, MutexGuard, PoisonError};

use access::Space;
use at_once::at_once;
use graphs::{Digest, WorkflowName};
use kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept as NotDeployed};
use kept_runs::{Keep, KeptParts, KeptRuns, KeptStart, NotKept, NotRead};
use kinegraph_deployments::Kept;
use kinegraph_runner::{Runner, Unavailable};
use kinegraph_runs::record::RecordWrite;
use kinegraph_runs::{RunId, StartKey};
use releases::Workflow;
use sqlite::{forward, memory};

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
}

/// A fault that the wrapper of runs' tables plants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RunsFault {
    /// It answers that it is unavailable, at every call.
    Unavailable,
    /// It answers that what it keeps cannot be read, at every call.
    Unreadable,
    /// It answers that it is unavailable at every start, and reads as the tables do.
    StartUnavailable,
    /// It answers that what a start reads cannot be read, at every start, and reads as the tables do.
    StartUnreadable,
    /// It answers a start as one whose run is not kept, which the port never answers a start.
    StartNoRun,
    /// It finds no run by a key, and keeps a start as the tables do, which finds the run that its key names as it keeps it.
    KeyUnfound,
    /// It gives each part's text back as a JSON array, from which no reply is written.
    NoObjects,
}

/// runs' tables in a database in memory, with one fault where it is told one.
#[derive(Debug)]
pub(crate) struct Runs {
    /// The tables.
    tables: runs_sqlite::Tables,
    /// The fault that it plants, where it was told one.
    fault: Mutex<Option<RunsFault>>,
    /// How many times each method was called.
    pub(crate) calls: Calls,
}

impl Default for Runs {
    fn default() -> Self {
        let mut connection = memory().unwrap();
        forward(&mut connection, &[runs_sqlite::MAKE_TABLES]).unwrap();
        Self {
            tables: runs_sqlite::Tables::new(connection),
            fault: Mutex::new(None),
            calls: Calls::default(),
        }
    }
}

impl Runs {
    /// Plants `fault`, from the next call on.
    pub(crate) fn plant(&self, fault: RunsFault) {
        *held(&self.fault) = Some(fault);
    }

    /// Returns whether it plants `fault`.
    fn has(&self, fault: RunsFault) -> bool {
        *held(&self.fault) == Some(fault)
    }

    /// Returns what every read answers, where it plants a fault of every call.
    fn refused(&self) -> Option<NotRead> {
        if self.has(RunsFault::Unavailable) {
            Some(NotRead::Unavailable)
        } else if self.has(RunsFault::Unreadable) {
            Some(NotRead::Unreadable)
        } else {
            None
        }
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
        ready(if let Some(refused) = self.refused() {
            Err(refused)
        } else if self.has(RunsFault::KeyUnfound) {
            Ok(None)
        } else {
            at_once(self.tables.named(space, workflow, key)).unwrap()
        })
    }

    fn start(
        &self,
        space: &Space,
        start: &KeptStart,
    ) -> impl Future<Output = Result<Keep, NotKept>> + Send {
        self.calls.count("start");
        ready(
            if self.has(RunsFault::Unavailable) || self.has(RunsFault::StartUnavailable) {
                Err(NotKept::Unavailable)
            } else if self.has(RunsFault::Unreadable) || self.has(RunsFault::StartUnreadable) {
                Err(NotKept::Unreadable)
            } else if self.has(RunsFault::StartNoRun) {
                Err(NotKept::NoRun)
            } else {
                at_once(self.tables.start(space, start)).unwrap()
            },
        )
    }

    fn parts(
        &self,
        space: &Space,
        run: &RunId,
        after: Option<NonZeroU64>,
    ) -> impl Future<Output = Result<Option<KeptParts>, NotRead>> + Send {
        self.calls.count("parts");
        ready(if let Some(refused) = self.refused() {
            Err(refused)
        } else {
            let mut kept = at_once(self.tables.parts(space, run, after)).unwrap();
            if self.has(RunsFault::NoObjects)
                && let Ok(Some(kept)) = &mut kept
            {
                for part in &mut kept.parts {
                    part.text = format!("[{}]", part.text);
                }
            }
            kept
        })
    }

    fn write(
        &self,
        space: &Space,
        run: &RunId,
        write: &RecordWrite,
    ) -> impl Future<Output = Result<(), NotKept>> + Send {
        self.calls.count("write");
        ready(at_once(self.tables.write(space, run, write)).unwrap())
    }
}

/// A fault that the wrapper of releases' tables plants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeploymentsFault {
    /// It answers that it is unavailable, at every call.
    Unavailable,
    /// It answers that what it keeps cannot be read, at every call.
    Unreadable,
    /// It answers that it is unavailable when a revision's texts are asked for, and reads a live revision as the tables do.
    RevisionsUnavailable,
    /// It answers each workflow's live revision by a digest under which no revision is kept.
    LiveUnkept,
    /// It gives each revision's document back as a text that is no JSON.
    NotJson,
}

/// releases' tables in a database in memory, with one fault where it is told one.
#[derive(Debug)]
pub(crate) struct Deployments {
    /// The tables.
    tables: releases_sqlite::Tables,
    /// The fault that it plants, where it was told one.
    fault: Mutex<Option<DeploymentsFault>>,
    /// How many times each method was called.
    pub(crate) calls: Calls,
}

impl Default for Deployments {
    fn default() -> Self {
        let mut connection = memory().unwrap();
        forward(&mut connection, &[releases_sqlite::MAKE_TABLES]).unwrap();
        Self {
            tables: releases_sqlite::Tables::new(connection),
            fault: Mutex::new(None),
            calls: Calls::default(),
        }
    }
}

impl Deployments {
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

    /// Returns what every call answers, where it plants a fault of every call.
    fn refused(&self) -> Option<kept_deployments::NotRead> {
        if self.has(DeploymentsFault::Unavailable) {
            Some(kept_deployments::NotRead::Unavailable)
        } else if self.has(DeploymentsFault::Unreadable) {
            Some(kept_deployments::NotRead::Unreadable)
        } else {
            None
        }
    }

    /// Keeps in `space`, through the tables and uncounted, a deployment over the space's last that makes `revisions` live, as they are and unchecked.
    pub(crate) fn deploy(&self, space: &Space, revisions: &[Kept]) {
        let after = at_once(self.tables.live(space)).unwrap().unwrap().last;
        let deployment = Deployment {
            after,
            live: revisions.to_vec(),
        };
        at_once(self.tables.keep(space, &deployment))
            .unwrap()
            .unwrap();
    }
}

impl KeptDeployments for Deployments {
    fn live(
        &self,
        space: &Space,
    ) -> impl Future<Output = Result<LiveKept, kept_deployments::NotRead>> + Send {
        self.calls.count("live");
        ready(
            self.refused()
                .map_or_else(|| at_once(self.tables.live(space)).unwrap(), Err),
        )
    }

    fn revisions(
        &self,
        space: &Space,
        asked: &BTreeSet<(WorkflowName, Digest)>,
    ) -> impl Future<Output = Result<Vec<Kept>, kept_deployments::NotRead>> + Send {
        self.calls.count("revisions");
        ready(if let Some(refused) = self.refused() {
            Err(refused)
        } else if self.has(DeploymentsFault::RevisionsUnavailable) {
            Err(kept_deployments::NotRead::Unavailable)
        } else {
            let mut kept = at_once(self.tables.revisions(space, asked)).unwrap();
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
        ready(self.refused().map_or_else(
            || at_once(self.tables.workflows(space, after, limit)).unwrap(),
            Err,
        ))
    }

    fn live_of(
        &self,
        space: &Space,
        workflow: &WorkflowName,
    ) -> impl Future<Output = Result<Option<Digest>, kept_deployments::NotRead>> + Send {
        self.calls.count("live_of");
        ready(if let Some(refused) = self.refused() {
            Err(refused)
        } else if self.has(DeploymentsFault::LiveUnkept) {
            Ok(Some(check::digest(&serde_json::json!("kept nowhere"))))
        } else {
            at_once(self.tables.live_of(space, workflow)).unwrap()
        })
    }

    fn keep(
        &self,
        space: &Space,
        deployment: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotDeployed>> + Send {
        self.calls.count("keep");
        ready(at_once(self.tables.keep(space, deployment)).unwrap())
    }
}

/// A runner that is told how to answer, and keeps each run that it is asked to carry out.
#[derive(Debug, Default)]
pub(crate) struct Told {
    /// Whether it answers that it did not reach what it carries runs on.
    unavailable: Mutex<bool>,
    /// Each run that it was asked to carry out, with its space, in the order asked.
    carried: Mutex<Vec<(Space, RunId)>>,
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
}
