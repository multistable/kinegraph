// SPDX-License-Identifier: Apache-2.0
//! A deployment that another was kept before, between its reading of what is live and its keep: judged again against the space as that one left it (deployments §5).

use std::collections::BTreeSet;
use std::future::Future;
use std::num::{NonZeroU8, NonZeroU32};
use std::sync::atomic::{AtomicBool, Ordering};

use access::Space;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept, NotRead};
use releases::Workflow;
use serde_json::json;

use crate::deploy::{body, by_document, deployed, live, made, made_at, number, read_back};
use crate::keeping::Keeping;
use crate::{document, kept, named};

/// An adapter that, at its first keep, first keeps another deployment over the space's last, as one made at once with it would be.
struct Racing {
    /// The adapter that keeps.
    inner: Keeping,
    /// The revision that the other deployment makes live.
    other: Kept,
    /// Whether the other deployment was kept.
    raced: AtomicBool,
}

impl KeptDeployments for Racing {
    fn live(&self, space: &Space) -> impl Future<Output = Result<LiveKept, NotRead>> + Send {
        self.inner.live(space)
    }

    fn revisions(
        &self,
        space: &Space,
        asked: &BTreeSet<(WorkflowName, Digest)>,
    ) -> impl Future<Output = Result<Vec<Kept>, NotRead>> + Send {
        self.inner.revisions(space, asked)
    }

    fn workflows(
        &self,
        space: &Space,
        after: Option<&WorkflowName>,
        limit: NonZeroU8,
    ) -> impl Future<Output = Result<Vec<Workflow>, NotRead>> + Send {
        self.inner.workflows(space, after, limit)
    }

    fn live_of(
        &self,
        space: &Space,
        workflow: &WorkflowName,
    ) -> impl Future<Output = Result<Option<Digest>, NotRead>> + Send {
        self.inner.live_of(space, workflow)
    }

    fn keep(
        &self,
        space: &Space,
        deployment: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotKept>> + Send {
        if !self.raced.swap(true, Ordering::Relaxed) {
            self.inner.deploy(space, std::slice::from_ref(&self.other));
        }
        self.inner.keep(space, deployment)
    }

    fn deployment(
        &self,
        space: &Space,
        number: NonZeroU32,
    ) -> impl Future<Output = Result<Option<releases::Deployment>, NotRead>> + Send {
        self.inner.deployment(space, number)
    }
}

/// A deployment that another was kept before is judged again against the space as that one left it, and kept after it.
///
/// Scenario: in an empty `shop`, a deployment states `orders` that gives 2; between its reading of what is live and its keep, another deployment makes `orders` that gives 9 live.
///
/// Expected behavior:
/// - it is numbered 2, and changes `orders`, where it would add it to the empty space, to the revision that gives 2;
/// - `orders`' live revision is the one that gives 2;
/// - it is kept with the instant that it was given, read once before it was first judged, and with the change that it made when judged again.
#[test]
fn a_deployment_that_another_was_kept_before_is_judged_again() {
    let other = document("orders", &json!(9));
    let adapter = Racing {
        inner: Keeping::default(),
        other: kept("orders", &other.to_string(), &[]),
        raced: AtomicBool::new(false),
    };
    let stated = document("orders", &json!(2));

    let reply = deployed(&adapter, &body(vec![by_document(&stated)], &[])).unwrap();

    assert_eq!(reply.number, number(2));
    assert_eq!(
        made(&reply.changes),
        vec![("orders".to_owned(), named(&stated, &[]), false)]
    );
    assert_eq!(
        (live(&adapter).revisions.iter())
            .map(|kept| kept.digest.clone())
            .collect::<Vec<_>>(),
        vec![named(&stated, &[])]
    );
    let kept = read_back(&adapter.inner, 2).unwrap();
    assert_eq!((kept.made_at, kept.changes), (made_at(), reply.changes));
}
