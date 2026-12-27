// SPDX-License-Identifier: Apache-2.0
//! What keeps the deployments in the tests of the program: releases' adapter in memory, through which each call goes but the readings of revisions that a test asks to fail, each answered with the fault that the test gives.

use std::collections::{BTreeSet, VecDeque};
use std::future::{Future, ready};
use std::num::{NonZeroU8, NonZeroU32};
use std::sync::{Mutex, PoisonError};

use at_once::at_once;
use kinegraph_access::Space;
use kinegraph_deployments::Kept;
use kinegraph_graphs::{Digest, WorkflowName};
use kinegraph_kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept, NotRead};
use kinegraph_releases::Workflow;

use crate::keeping_deployments::Keeping;

/// What keeps the deployments, as the crate's head says.
#[derive(Default)]
pub(crate) struct Deployed {
    /// The adapter that keeps them.
    kept: Keeping,
    /// The faults with which the next readings of revisions are answered, one each, in their order.
    faults: Mutex<VecDeque<NotRead>>,
}

impl Deployed {
    /// Keeps in `space` a deployment that makes `revisions` live, as the adapter's own `deploy` does.
    pub(crate) fn deploy(&self, space: &Space, revisions: &[Kept]) {
        self.kept.deploy(space, revisions);
    }

    /// Answers the next readings of revisions with `faults`, one each, in their order.
    pub(crate) fn fail(&self, faults: &[NotRead]) {
        let mut kept = self.faults.lock().unwrap_or_else(PoisonError::into_inner);
        kept.extend(faults.iter().copied());
    }
}

impl KeptDeployments for Deployed {
    fn live(&self, space: &Space) -> impl Future<Output = Result<LiveKept, NotRead>> + Send {
        ready(at_once(self.kept.live(space)).unwrap())
    }

    fn revisions(
        &self,
        space: &Space,
        asked: &BTreeSet<(WorkflowName, Digest)>,
    ) -> impl Future<Output = Result<Vec<Kept>, NotRead>> + Send {
        let fault = (self.faults.lock().unwrap_or_else(PoisonError::into_inner)).pop_front();
        if let Some(fault) = fault {
            return ready(Err(fault));
        }
        ready(at_once(self.kept.revisions(space, asked)).unwrap())
    }

    fn workflows(
        &self,
        space: &Space,
        after: Option<&WorkflowName>,
        limit: NonZeroU8,
    ) -> impl Future<Output = Result<Vec<Workflow>, NotRead>> + Send {
        ready(at_once(self.kept.workflows(space, after, limit)).unwrap())
    }

    fn live_of(
        &self,
        space: &Space,
        workflow: &WorkflowName,
    ) -> impl Future<Output = Result<Option<Digest>, NotRead>> + Send {
        ready(at_once(self.kept.live_of(space, workflow)).unwrap())
    }

    fn keep(
        &self,
        space: &Space,
        deployment: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotKept>> + Send {
        ready(at_once(self.kept.keep(space, deployment)).unwrap())
    }

    fn deployment(
        &self,
        space: &Space,
        number: NonZeroU32,
    ) -> impl Future<Output = Result<Option<kinegraph_releases::Deployment>, NotRead>> + Send {
        ready(at_once(self.kept.deployment(space, number)).unwrap())
    }
}
