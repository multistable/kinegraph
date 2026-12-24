// SPDX-License-Identifier: Apache-2.0
//! `checked_graph`: the graph of one revision of a workflow, by its digest, as this build's check makes it of the texts that were kept (deployments §1).

use std::collections::BTreeSet;

use access::Space;
use check::Graph;
use deployments::Unchecked;
use graphs::{Digest, Finding, WorkflowName};
use kept_deployments::{KeptDeployments, NotRead};

/// Why `checked_graph` answers no graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotChecked {
    /// No revision of the workflow is kept under the digest.
    NotFound,
    /// What keeps the deployments did not serve the call.
    Unavailable,
    /// What keeps the deployments cannot read back what it holds, or gave back texts that are not the revision that they were kept as: a fault of the server's own.
    Unreadable,
    /// This build's check refuses the revision's document beside the manifests that it was kept with, by each of its findings, as the check gives them.
    Refused(Vec<Finding>),
}

/// Returns the graph of the revision of `workflow` kept in `space` under `digest`, as `kept` keeps it: its texts read by [`Kept::revision`](deployments::Kept::revision), the one way in which kept texts are read, and checked beside the manifests that it was kept with by [`Kept::checked`](deployments::Kept::checked), as a revision that a deployment states by its digest is.
///
/// # Errors
///
/// [`NotChecked::NotFound`] where `kept` keeps no revision of the workflow under the digest; [`NotChecked::Unreadable`] where the texts that it gives back are not the revision that they were kept as; [`NotChecked::Refused`] where the check refuses the revision; and [`NotChecked::Unavailable`] and [`NotChecked::Unreadable`] as `kept` answers.
pub async fn checked_graph(
    kept: &impl KeptDeployments,
    space: &Space,
    workflow: &WorkflowName,
    digest: &Digest,
) -> Result<Graph, NotChecked> {
    let asked = BTreeSet::from([(workflow.clone(), digest.clone())]);
    let found = (kept.revisions(space, &asked).await).map_err(|not_read| match not_read {
        NotRead::Unavailable => NotChecked::Unavailable,
        NotRead::Unreadable => NotChecked::Unreadable,
    })?;
    // The port finds a revision for its own workflow alone, under the digest asked.
    let revision = found.into_iter().next().ok_or(NotChecked::NotFound)?;
    match revision.checked() {
        Ok(checked) => Ok(checked.graph().clone()),
        Err(Unchecked::Astray) => Err(NotChecked::Unreadable),
        Err(Unchecked::Refused(findings)) => Err(NotChecked::Refused(findings)),
    }
}
