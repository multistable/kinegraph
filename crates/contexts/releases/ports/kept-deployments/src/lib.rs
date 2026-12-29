// SPDX-License-Identifier: Apache-2.0
//! What keeps the deployments of each space: what releases asks of its store, to judge a deployment against what is live, to keep it, to answer `workflows`, `revision` and `deployment` (deployments §1, §5, §7; API §7.2), and to give what a start asks of releases, a workflow's live revision, and what a start or a run's step asks, a kept revision's checked graph.
//!
//! A revision is kept as the texts of its document and its manifests, a [`Kept`], and read back as those texts, byte for byte: what keeps them judges nothing, so before a build uses the texts that it reads back, it holds them to the workflow and the digest that they were kept under, and checks again, by one check, a revision that a deployment states by its digest or whose graph a start or a run's step asks for (deployments §3). Under a workflow and a digest an adapter answers only the texts that were kept under them; texts that make another revision are the store's fault, which `deploy` answers apart from any refusal, and `revision` as a fault of the server's own. A deployment is kept with the revisions that it made live, numbered in its space from 1 with no gap, over the number that it was judged against; where another was kept in the space since, it is [`NotKept::Moved`] and nothing of it is kept, so no deployment is kept over what it did not judge. Comparing that number with the space's last and keeping are one step: of deployments kept at once over one number, one is kept and each other is [`NotKept::Moved`], so no two deployments of a space share a number.
//!
//! Names are ordered as their bytes compare, never by a language's collation: `re-run` comes before `refunds`, since `-` is a lower byte than `f`.
//!
//! A deployment is kept whole, as deployments §5 says: its number, who made it and when, whether it pruned, its labels, its evidence, its changes, and the revisions that it made live; the workflows that it retired have no live revision after it, and their revisions stay kept. [`KeptDeployments::deployment`] reads it back by its number, as it was kept, evidence as the value that it was given. A deployment kept by a build before this one was kept with its number and what it made live alone, so it has no record of who made it: [`KeptDeployments::deployment`] gives none for its number, as for a number that names no deployment, since a release before the first promises nothing of what an earlier one kept (versions, its opening). And such a build, side by side with this one over one store, lists the live workflows alone, a retired one not among them.
//!
//! What two adapters say alike of the port's types, this crate says once for both: a digest and a workflow's name, each read from its text, [`digest_of`] and [`workflow_of`]; a deployment's number, read from a store's whole number, [`counted`]; the lists of what differs in a workflow, each by its name, [`listed`], and each read back, [`read_list`]; and a [`NotKept`] made from the [`NotRead`] of what a keep reads.
//!
//! Each adapter passes [`suite`], which it is handed empty. Four things an adapter holds in its own tests, since [`suite`] cannot: its [`NotRead::Unavailable`], since only it can make its store stop; its [`NotRead::Unreadable`], since only it can plant in its store what it cannot read; that a deployment whose keep it answers [`NotKept::Unavailable`] is kept whole or not at all, since only it can make its store fail a keep part of the way through; and, against its store with two connections, that of two keeps at once over one `after`, one is kept, since [`suite`] awaits each keep before the next, so an adapter that reads the last number and keeps in two steps passes it. `kinegraph-at-once` runs the suite, or a caller of the port, over an adapter that answers at once, with no runtime.

mod suite;

use std::collections::BTreeSet;
use std::future::Future;
use std::num::{NonZeroU8, NonZeroU32};

use access::Space;
use deployments::Kept;
use graphs::{Digest, Instant, KindAndVersion, Name, WorkflowName};
use releases::{Change, Differs, Labels, Workflow};
use serde_json::{Map, Value};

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

    /// Returns the workflows of `space`, each that has a revision kept, by its name with the digest of its live revision, or with none where it was retired and has none, in the order of their names, compared byte by byte, at most `limit` of them. Where `after` is given, they start at the first name that follows it in that order, whether or not `after` names a workflow of the space: the port does not hold what a client sends back as `after` (API §5) to be a name that the space has.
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

    /// Keeps `deployment` in `space`, all of it or none of it, and returns its number: the one after its `after`. Each revision that it made live is kept, where it is not yet, and is its workflow's live one; one kept already keeps the texts that it was first kept with. Each workflow of a `retired` change has no live revision after it, and its revisions stay kept. Who made it, when, whether it pruned, its labels, its evidence and its changes are kept as they are given, for [`KeptDeployments::deployment`] to read back. To keep it, a keep reads the number of the space's last deployment, and whether each revision that it made live is kept already.
    ///
    /// Comparing `after` with the space's last number and keeping are one step: of deployments kept at once over one `after`, one is kept and each other is [`NotKept::Moved`], so no two deployments of a space share a number. Each adapter holds this in its own tests, as the crate's head says, since [`suite`] cannot.
    ///
    /// # Errors
    ///
    /// [`NotKept::Moved`] where the number of the space's last deployment is not `deployment`'s `after`, below it or above it; [`NotKept::Unavailable`] where the store did not serve the call, as where the space's last number is the largest that a number can be, after which there is none; and [`NotKept::Unreadable`] where what it holds, of what the keep reads, cannot be read back as it was kept. Where it is [`NotKept::Moved`] or [`NotKept::Unreadable`], nothing of it is kept. Where it is [`NotKept::Unavailable`], it is kept whole or not at all, and this answer does not say which, as where the answer to the store's last step is lost: where it was kept, the next keep over the same `after` is [`NotKept::Moved`].
    fn keep(
        &self,
        space: &Space,
        deployment: &Deployment,
    ) -> impl Future<Output = Result<NonZeroU32, NotKept>> + Send;

    /// Returns the deployment numbered `number` in `space`, as it was kept: who made it and when, whether it pruned, its labels, its evidence, equal as a value to what it was given, and its changes, in the order of their workflows' names, which is the order in which a deployment makes them (deployments §7). None where no deployment of that number was kept in the space, or where one was kept with no record of who made it, by a build before this one.
    fn deployment(
        &self,
        space: &Space,
        number: NonZeroU32,
    ) -> impl Future<Output = Result<Option<releases::Deployment>, NotRead>> + Send;
}

/// What is live in a space, as [`KeptDeployments::live`] reads it at one instant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveKept {
    /// The number of the space's last deployment; none where none was kept in it.
    pub last: Option<NonZeroU32>,
    /// The live revision of each of the space's workflows that has one, as it was kept, in the order of their names, compared byte by byte.
    pub revisions: Vec<Kept>,
}

/// A deployment that was made, as it is to be kept (deployments §5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deployment {
    /// The number of the space's last deployment in the [`LiveKept`] that the deployment was judged against; none where none was kept in the space.
    pub after: Option<NonZeroU32>,
    /// The name of the principal that made it (principals §2).
    pub made_by: String,
    /// When it was made: the server's clock as it took the request.
    pub made_at: Instant,
    /// Whether it pruned.
    pub prune: bool,
    /// Its labels; empty where it was given none.
    pub labels: Labels,
    /// Its evidence; none where it was given none, and an empty object where it was given one.
    pub evidence: Option<Map<String, Value>>,
    /// Each revision that it made live, at most one of each workflow, each the revision of one of its `added` or `changed` changes; empty where it made none live.
    pub live: Vec<Kept>,
    /// Its changes, in the order of their workflows' names: of a workflow added or changed, with the revision that it made live; of one retired, with none.
    pub changes: Vec<Change>,
}

/// Why nothing is read of what is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// What keeps the deployments did not serve the call, for any cause but the one that [`NotRead::Unreadable`] names: it did not answer, it answered that it cannot for now, or it failed the call. Nothing is known of what it holds.
    Unavailable,
    /// What keeps the deployments answered, and what it holds cannot be read back as it was kept: a value, a row, or the store's own structure, such as a table that is gone or a damaged page. Nothing that it gave is taken, and asking again is answered the same until what it holds is mended.
    Unreadable,
}

/// Why a keep gives no number. Of [`NotKept::Unavailable`] alone, the deployment may be kept all the same, as [`KeptDeployments::keep`] says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotKept {
    /// Another deployment was kept in the space since the one that it was judged against.
    Moved,
    /// What keeps the deployments did not serve the call, as [`NotRead::Unavailable`] says of a read: the deployment is kept whole or not at all, and this does not say which.
    Unavailable,
    /// What keeps the deployments answered, and what it holds, of what the keep reads, cannot be read back as it was kept, as [`NotRead::Unreadable`] says of a read.
    Unreadable,
}

/// Why a deployment is not kept, where what the keep reads was not read, as `not_read` says: [`NotRead::Unavailable`] is `Unavailable` and [`NotRead::Unreadable`] is `Unreadable`.
impl From<NotRead> for NotKept {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

/// Returns the digest that `text`, as a store keeps one, writes.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where it is not written as deployments §1 writes one.
pub fn digest_of(text: &str) -> Result<Digest, NotRead> {
    text.parse().map_err(|_| NotRead::Unreadable)
}

/// Returns the workflow's name that `text`, as a store keeps one, writes.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where it is not written as a workflow's name is.
pub fn workflow_of(text: &str) -> Result<WorkflowName, NotRead> {
    WorkflowName::written(text).ok_or(NotRead::Unreadable)
}

/// Returns the number of a deployment that `number`, a whole number that a store keeps, writes. It is held to its range here, whatever the store's own check admits.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where it is below 1, or past 2³² − 1, the last that a deployment's number can be.
pub fn counted(number: i64) -> Result<NonZeroU32, NotRead> {
    (u32::try_from(number).ok())
        .and_then(NonZeroU32::new)
        .ok_or(NotRead::Unreadable)
}

/// The name of the list of the nodes that differ.
const NODES: &str = "nodes";

/// The name of the list of the document's other fields that differ.
const FIELDS: &str = "fields";

/// The name of the list of the kinds that differ, each with its version.
const KINDS: &str = "kinds";

/// Returns the three lists of what differs, each by the name under which a store keeps it, as texts.
#[must_use]
pub fn listed(differs: &Differs) -> [(&'static str, Vec<&str>); 3] {
    [
        (
            NODES,
            differs.nodes.iter().map(|name| name.0.as_str()).collect(),
        ),
        (FIELDS, differs.fields.iter().map(String::as_str).collect()),
        (
            KINDS,
            differs.kinds.iter().map(|kind| kind.0.as_str()).collect(),
        ),
    ]
}

/// Reads `names`, the texts of the list that [`listed`] gives the name `list`, into `differs`, in the place of what that list holds there.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where `list` is none of the three names, a node's text is not written as a node's id is, or a kind's as a kind with its version is.
pub fn read_list(differs: &mut Differs, list: &str, names: Vec<String>) -> Result<(), NotRead> {
    match list {
        NODES => {
            differs.nodes = (names.iter())
                .map(|name| Name::written(name).ok_or(NotRead::Unreadable))
                .collect::<Result<_, _>>()?;
        }
        FIELDS => differs.fields = names,
        KINDS => {
            differs.kinds = (names.iter())
                .map(|kind| KindAndVersion::written(kind).ok_or(NotRead::Unreadable))
                .collect::<Result<_, _>>()?;
        }
        _ => return Err(NotRead::Unreadable),
    }
    Ok(())
}
