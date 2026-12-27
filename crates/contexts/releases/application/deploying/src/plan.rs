// SPDX-License-Identifier: Apache-2.0
//! `plan`: what a deployment would change, judged as `deploy` judges it against what is live in a space, and not kept (deployments §6; API §7.2).

use access::Space;
use deployments::{Live, Unmade};
use kept_deployments::{KeptDeployments, NotRead};
use releases::{Deploy, PlanReply};

use crate::deploy::{asked, given};

/// Why `plan` answers no plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPlanned {
    /// What keeps the deployments did not serve the call.
    Unavailable,
    /// What keeps the deployments cannot read back what it holds, or gave back texts that the domain's `deploy` answers as [`Unmade::KeptAstray`]; or a text that the use case wrote of a stated object is not read back by the check's parse: a fault of the server's own, as `deploy` answers it.
    Unreadable,
}

/// Returns what the deployment that `body` states would do in `space`: the changes that it would make, judged as `deploy` judges it, by the first two stages against what is live and the revisions kept under the digests that it states; or the refusal that it would get. Nothing is kept, and no number is taken (API §7.2's table of what each call changes).
///
/// A refusal is a plan, answered as one: the plan was made, and says what the deployment would be told (API §7.2).
///
/// # Errors
///
/// [`NotPlanned::Unavailable`] and [`NotPlanned::Unreadable`] as `kept` answers; and [`NotPlanned::Unreadable`] where the domain's `deploy` answers [`Unmade::KeptAstray`], or a text written of a stated object is not read back.
pub async fn plan(
    kept: &impl KeptDeployments,
    space: &Space,
    body: &Deploy,
) -> Result<PlanReply, NotPlanned> {
    let (given, _) = given(body).ok_or(NotPlanned::Unreadable)?;
    let live = (kept.live(space).await).map_err(not_read)?;
    let found = (kept.revisions(space, &asked(&given)).await).map_err(not_read)?;
    match deployments::deploy(&given, &Live::read(&live.revisions), &found) {
        Ok(made) => Ok(PlanReply::Changes {
            changes: made.changes().to_vec(),
        }),
        Err(Unmade::Refused(refusal)) => Ok(PlanReply::Refusal { refusal }),
        Err(Unmade::KeptAstray {
            workflow: _,
            revision: _,
        }) => Err(NotPlanned::Unreadable),
    }
}

/// Returns why no plan is answered where `kept` read nothing.
const fn not_read(not_read: NotRead) -> NotPlanned {
    match not_read {
        NotRead::Unavailable => NotPlanned::Unavailable,
        NotRead::Unreadable => NotPlanned::Unreadable,
    }
}
