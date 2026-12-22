// SPDX-License-Identifier: Apache-2.0
//! What keeps the deployments of each space: what releases asks of its store, to judge a deployment against what is live, to keep it, and to answer `workflows` and `revision` (deployments §1, §7; API §7.2).
//!
//! A revision is kept as the texts of its document and its manifests, a [`Kept`], and read back as those texts, byte for byte: what keeps them judges nothing, so a build parses and checks again whatever it reads back. Under a workflow and a digest an adapter answers only the texts that were kept under them; texts that make another revision are the store's fault, which `deploy` answers apart from any refusal. A deployment is kept with the revisions that it made live, numbered in its space from 1 with no gap, over the number that it was judged against; where another was kept in the space since, it is [`NotKept::Moved`] and nothing of it is kept, so no deployment is kept over what it did not judge.
//!
//! Of what deployments §5 says is kept of a deployment, this build keeps its number and what it made live. Who made it and when, its labels and its evidence are not kept: `deploy` takes no labels and no evidence in this build, and no call of it reads a deployment back by its number. So [`suite`] holds an adapter to what [`KeptDeployments::live`], [`KeptDeployments::revisions`] and [`KeptDeployments::workflows`] answer after each deployment, and to nothing else of the deployment itself.
//!
//! Each adapter passes [`suite`], which it is handed empty. An adapter whose store can fail to answer holds its [`Unavailable`] in its own tests, since only it can make its store stop. [`at_once`] runs the suite, or a caller of the port, over an adapter that answers at once, with no runtime.

mod suite;

use std::future::Future;
use std::num::{NonZeroU8, NonZeroU32};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use access::Space;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use releases::Workflow;

pub use suite::{Broken, Clause, suite};

/// What keeps the deployments of each space, and the revisions that they made live.
pub trait KeptDeployments {
    /// Returns what is live in `space`: the number of its last deployment, and the live revision of each of its workflows, both as they stood at one instant.
    fn live(&self, space: &Space) -> impl Future<Output = Result<LiveKept, Unavailable>> + Send;

    /// Returns the revision kept in `space` of each workflow of `asked` under the digest beside it, in the order asked, leaving out each that is not kept.
    fn revisions(
        &self,
        space: &Space,
        asked: &[(WorkflowName, Digest)],
    ) -> impl Future<Output = Result<Vec<Kept>, Unavailable>> + Send;

    /// Returns the workflows of `space`, each by its name with the digest of its live revision, in the order of their names as text, from the first whose name follows `after` where it is given, and at most `limit` of them.
    fn workflows(
        &self,
        space: &Space,
        after: Option<&WorkflowName>,
        limit: NonZeroU8,
    ) -> impl Future<Output = Result<Vec<Workflow>, Unavailable>> + Send;

    /// Keeps `deployment` in `space`, all of it or none of it, and returns its number: the one after its `after`. Each revision that it made live is kept, where it is not yet, and is its workflow's live one.
    ///
    /// # Errors
    ///
    /// [`NotKept::Moved`] where the number of the space's last deployment is not `deployment`'s `after`, and [`NotKept::Unavailable`] where the store did not answer; in either, nothing of it is kept.
    fn keep(
        &self,
        space: &Space,
        deployment: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotKept>> + Send;
}

/// What is live in a space, as [`KeptDeployments::live`] reads it at one instant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveKept {
    /// The number of the space's last deployment; none where none was kept in it.
    pub last: Option<NonZeroU32>,
    /// The live revision of each of the space's workflows that has one, as it was kept, in the order of their names as text.
    pub revisions: Vec<Kept>,
}

/// A deployment that was made, as it is to be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deployment {
    /// The number of the space's last deployment in the [`LiveKept`] that the deployment was judged against; none where none was kept in the space.
    pub after: Option<NonZeroU32>,
    /// Each revision that it made live, at most one of each workflow; empty where it changed nothing. This build retires no workflow, since it does not prune.
    pub live: Vec<Kept>,
}

/// What keeps the deployments did not answer, so nothing is known of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unavailable;

/// Why a deployment is not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotKept {
    /// Another deployment was kept in the space since the one that it was judged against.
    Moved,
    /// What keeps the deployments did not answer.
    Unavailable,
}

/// Returns the output of `future` where it is ready when it is first asked, or none where it is not.
///
/// A test runs [`suite`], or what calls the port, with it over an adapter that answers at once, with no runtime.
pub fn at_once<F: Future>(future: F) -> Option<F::Output> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => Some(output),
        Poll::Pending => None,
    }
}
