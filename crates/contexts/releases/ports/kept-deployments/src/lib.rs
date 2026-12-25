// SPDX-License-Identifier: Apache-2.0
//! What keeps the deployments of each space: what releases asks of its store, to judge a deployment against what is live, to keep it, to answer `workflows` and `revision` (deployments §1, §7; API §7.2), and to give what a start asks of releases, a workflow's live revision, and what a start or a run's step asks, a kept revision's checked graph.
//!
//! A revision is kept as the texts of its document and its manifests, a [`Kept`], and read back as those texts, byte for byte: what keeps them judges nothing, so before a build uses the texts that it reads back, it holds them to the workflow and the digest that they were kept under, and checks again, by one check, a revision that a deployment states by its digest or whose graph a start or a run's step asks for (deployments §3). Under a workflow and a digest an adapter answers only the texts that were kept under them; texts that make another revision are the store's fault, which `deploy` answers apart from any refusal, and `revision` as a fault of the server's own. A deployment is kept with the revisions that it made live, numbered in its space from 1 with no gap, over the number that it was judged against; where another was kept in the space since, it is [`NotKept::Moved`] and nothing of it is kept, so no deployment is kept over what it did not judge. Comparing that number with the space's last and keeping are one step: of deployments kept at once over one number, one is kept and each other is [`NotKept::Moved`], so no two deployments of a space share a number.
//!
//! Names are ordered as their bytes compare, never by a language's collation: `re-run` comes before `refunds`, since `-` is a lower byte than `f`.
//!
//! Of what deployments §5 says is kept of a deployment, this build keeps its number and what it made live. Who made it and when, its labels and its evidence are not kept: `deploy` takes no labels and no evidence in this build, and no call of it reads a deployment back by its number. So [`suite`] holds an adapter to what [`KeptDeployments::live`], [`KeptDeployments::revisions`], [`KeptDeployments::workflows`] and [`KeptDeployments::live_of`] answer after the deployments, and to nothing else of the deployment itself.
//!
//! Each adapter passes [`suite`], which it is handed empty. Three things an adapter holds in its own tests, since [`suite`] cannot: its [`NotRead::Unavailable`], since only it can make its store stop; its [`NotRead::Unreadable`], since only it can plant in its store what it cannot read; and, against its store with two connections, that of two keeps at once over one `after`, one is kept, since [`suite`] awaits each keep before the next, so an adapter that reads the last number and keeps in two steps passes it. `kinegraph-at-once` runs the suite, or a caller of the port, over an adapter that answers at once, with no runtime.

mod suite;

use std::collections::BTreeSet;
use std::future::Future;
use std::num::{NonZeroU8, NonZeroU32};

use access::Space;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use releases::Workflow;

pub use suite::{Broken, Clause, suite};

/// What keeps the deployments of each space, and the revisions that they made live.
pub trait KeptDeployments {
    /// Returns what is live in `space`: the number of its last deployment, and the live revision of each of its workflows, both as they stood at one instant, the revisions in the order of their workflows' names, compared byte by byte.
    fn live(&self, space: &Space) -> impl Future<Output = Result<LiveKept, NotRead>> + Send;

    /// Returns the revision kept in `space` of each workflow of `asked` under the digest beside it, in no stated order, leaving out each that is not kept: under each workflow and digest, the texts that were kept under them, and no others.
    fn revisions(
        &self,
        space: &Space,
        asked: &BTreeSet<(WorkflowName, Digest)>,
    ) -> impl Future<Output = Result<Vec<Kept>, NotRead>> + Send;

    /// Returns the workflows of `space`, each by its name with the digest of its live revision, in the order of their names, compared byte by byte, at most `limit` of them. Where `after` is given, they start at the first name that follows it in that order, whether or not `after` names a workflow of the space: the port does not hold what a client sends back as `after` (API §5) to be a name that the space has.
    fn workflows(
        &self,
        space: &Space,
        after: Option<&WorkflowName>,
        limit: NonZeroU8,
    ) -> impl Future<Output = Result<Vec<Workflow>, NotRead>> + Send;

    /// Returns the digest of the live revision of `workflow` in `space`, or none where the space has no live revision of it: the digest that `live` and `workflows` give for that workflow at one instant.
    fn live_of(
        &self,
        space: &Space,
        workflow: &WorkflowName,
    ) -> impl Future<Output = Result<Option<Digest>, NotRead>> + Send;

    /// Keeps `deployment` in `space`, all of it or none of it, and returns its number: the one after its `after`. Each revision that it made live is kept, where it is not yet, and is its workflow's live one; one kept already keeps the texts that it was first kept with. To keep it, a keep reads the number of the space's last deployment, and whether each revision that it made live is kept already.
    ///
    /// Comparing `after` with the space's last number and keeping are one step: of deployments kept at once over one `after`, one is kept and each other is [`NotKept::Moved`], so no two deployments of a space share a number. Each adapter holds this in its own tests, as the crate's head says, since [`suite`] cannot.
    ///
    /// # Errors
    ///
    /// [`NotKept::Moved`] where the number of the space's last deployment is not `deployment`'s `after`, below it or above it; [`NotKept::Unavailable`] where the store did not serve the call, as where the space's last number is the largest that a number can be, after which there is none; and [`NotKept::Unreadable`] where what it holds, of what the keep reads, cannot be read back as it was kept. In each, nothing of it is kept.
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
    /// The live revision of each of the space's workflows that has one, as it was kept, in the order of their names, compared byte by byte.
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

/// Why nothing is read of what is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// What keeps the deployments did not serve the call, for any cause but the one that [`NotRead::Unreadable`] names: it did not answer, it answered that it cannot for now, or it failed the call. Nothing is known of what it holds.
    Unavailable,
    /// What keeps the deployments answered, and what it holds cannot be read back as it was kept: a value, a row, or the store's own structure, such as a table that is gone or a damaged page. Nothing that it gave is taken, and asking again is answered the same until what it holds is mended.
    Unreadable,
}

/// Why a deployment is not kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotKept {
    /// Another deployment was kept in the space since the one that it was judged against.
    Moved,
    /// What keeps the deployments did not serve the call, as [`NotRead::Unavailable`] says of a read.
    Unavailable,
    /// What keeps the deployments answered, and what it holds, of what the keep reads, cannot be read back as it was kept, as [`NotRead::Unreadable`] says of a read.
    Unreadable,
}
