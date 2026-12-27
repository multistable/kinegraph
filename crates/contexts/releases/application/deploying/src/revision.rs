// SPDX-License-Identifier: Apache-2.0
//! `revision`: one revision of a workflow, by its digest, read whole as it was kept (deployments §1, API §7.2); and [`kept_under`], the lookup of one revision kept under a digest.

use std::collections::BTreeSet;

use access::Space;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::{KeptDeployments, NotRead};
use releases::{RevisionBody, RevisionReply};

/// Why `revision` answers no revision, or `deployment` no deployment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAnswered {
    /// No revision of the workflow is kept under the digest; or, of `deployment`, no deployment is kept under the number, with a record of who made it.
    NotFound,
    /// What keeps the deployments did not serve the call.
    Unavailable,
    /// What keeps the deployments cannot read back what it holds, or, of `revision`, gave back texts that [`Kept::revision`] does not read: a fault of the server's own.
    Unreadable,
}

/// Returns the revision of `body`'s workflow kept in `space` under `body`'s digest, as `kept` keeps it: its document, and each of its manifests in the order kept, read from their texts and held to the workflow and the digest by [`Kept::revision`](deployments::Kept::revision), the one way in which kept texts are read, and not checked.
///
/// # Errors
///
/// [`NotAnswered::NotFound`] where `kept` keeps no revision of the workflow under the digest; [`NotAnswered::Unreadable`] where [`Kept::revision`] does not read the texts that it gives back; and [`NotAnswered::Unavailable`] and [`NotAnswered::Unreadable`] as `kept` answers.
pub async fn revision(
    kept: &impl KeptDeployments,
    space: &Space,
    body: &RevisionBody,
) -> Result<RevisionReply, NotAnswered> {
    let found =
        (kept_under(kept, space, &body.workflow, &body.revision).await).map_err(|not_read| {
            match not_read {
                NotRead::Unavailable => NotAnswered::Unavailable,
                NotRead::Unreadable => NotAnswered::Unreadable,
            }
        })?;
    let revision = found.ok_or(NotAnswered::NotFound)?;
    let (document, manifests) = (revision.revision())
        .ok_or(NotAnswered::Unreadable)?
        .into_parts();
    Ok(RevisionReply {
        document,
        manifests,
    })
}

/// Returns the revision kept in `space` under `digest` of `workflow`, as `kept` keeps it: its texts as they were kept, not yet read; or none where `kept` keeps no revision of the workflow under the digest.
///
/// # Errors
///
/// [`NotRead`] as `kept` answers it.
pub(crate) async fn kept_under(
    kept: &impl KeptDeployments,
    space: &Space,
    workflow: &WorkflowName,
    digest: &Digest,
) -> Result<Option<Kept>, NotRead> {
    let asked = BTreeSet::from([(workflow.clone(), digest.clone())]);
    let found = kept.revisions(space, &asked).await?;
    // The port finds a revision for its own workflow alone, under the digest asked.
    Ok(found.into_iter().next())
}
