// SPDX-License-Identifier: Apache-2.0
//! `live_revision`: the digest of the live revision of one workflow of a space, as a start reads it (deployments §1).

use access::Space;
use graphs::{Digest, WorkflowName};
use kept_deployments::KeptDeployments;

/// Why what is kept is not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// What keeps the deployments did not serve the call.
    Unavailable,
    /// What keeps the deployments cannot read back what it holds: a fault of the server's own.
    Unreadable,
}

/// Returns the digest of the live revision of `workflow` in `space`, as `kept` keeps it, or none where the space has no live revision of it.
///
/// # Errors
///
/// [`NotRead::Unavailable`] and [`NotRead::Unreadable`] as `kept` answers.
pub async fn live_revision(
    kept: &impl KeptDeployments,
    space: &Space,
    workflow: &WorkflowName,
) -> Result<Option<Digest>, NotRead> {
    (kept.live_of(space, workflow).await).map_err(|not_read| match not_read {
        kept_deployments::NotRead::Unavailable => NotRead::Unavailable,
        kept_deployments::NotRead::Unreadable => NotRead::Unreadable,
    })
}
