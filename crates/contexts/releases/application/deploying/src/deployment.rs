// SPDX-License-Identifier: Apache-2.0
//! `deployment`: one deployment of a space, read back whole by its number, with its evidence (deployments §5; API §7.2).

use access::Space;
use kept_deployments::{KeptDeployments, NotRead};
use releases::{Deployment, DeploymentBody};

use crate::NotAnswered;

/// Returns the deployment of `space` numbered as `body` says, as `kept` kept it: who made it and when, whether it pruned, its labels, its evidence and its changes.
///
/// # Errors
///
/// [`NotAnswered::NotFound`] where `kept` gives none for the number: no deployment of that number was kept in the space, or one was kept by a build before this one, with no record of who made it; and [`NotAnswered::Unavailable`] and [`NotAnswered::Unreadable`] as `kept` answers.
pub async fn deployment(
    kept: &impl KeptDeployments,
    space: &Space,
    body: &DeploymentBody,
) -> Result<Deployment, NotAnswered> {
    let found = (kept.deployment(space, body.number).await).map_err(|not_read| match not_read {
        NotRead::Unavailable => NotAnswered::Unavailable,
        NotRead::Unreadable => NotAnswered::Unreadable,
    })?;
    found.ok_or(NotAnswered::NotFound)
}
