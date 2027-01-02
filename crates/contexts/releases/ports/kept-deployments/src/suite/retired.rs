// SPDX-License-Identifier: Apache-2.0
//! The suite's clause [`Clause::Retired`]: a fifth deployment of the space, which prunes and retires `re-run`, live in the other space too.

use std::num::NonZeroU8;

use access::Space;
use deployments::Kept;
use graphs::Digest;
use releases::{Change, Workflow};

use super::revisions::Revisions;
use super::{Broken, Clause, asked, number, numbers, over, read, same, standing, workflow};
use crate::{Deployment, KeptDeployments, LiveKept};

/// Holds a fifth deployment in `space`, which prunes and retires `re-run`, to [`Clause::Retired`], and that `other`, where `re-run` is live too, stands as it stood by each read asked of `space`.
pub(super) async fn retired(
    adapter: &impl KeptDeployments,
    space: &Space,
    other: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let clause = Clause::Retired;
    let fifth = adapter.keep(space, &retiring(kept)).await;
    numbers(fifth, Ok(number(5)), clause)?;
    let here = asked_of(adapter, space, kept).await?;
    let there = asked_of(adapter, other, kept).await?;
    same(
        &(here, there),
        &(
            (
                standing(Some(5), &[&kept.orders, &kept.refunds]),
                None,
                vec![
                    workflow(&kept.orders),
                    Workflow {
                        name: kept.rerun.workflow.clone(),
                        revision: None,
                    },
                    workflow(&kept.refunds),
                ],
                vec![kept.rerun.clone()],
            ),
            (
                standing(Some(1), &[&kept.changed, &kept.rerun_elsewhere]),
                Some(kept.rerun.digest.clone()),
                vec![workflow(&kept.changed), workflow(&kept.rerun)],
                vec![kept.rerun_elsewhere.clone()],
            ),
        ),
        clause,
    )
}

/// Returns what `space` answers of what is live and of `re-run`: `live`, `live_of` of `re-run`, the whole list of `workflows`, and the revision of `re-run` asked for by its digest.
async fn asked_of(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
) -> Result<(LiveKept, Option<Digest>, Vec<Workflow>, Vec<Kept>), Broken> {
    let clause = Clause::Retired;
    let rerun = asked(&[&kept.rerun]);
    Ok((
        read(adapter.live(space).await, clause)?,
        read(adapter.live_of(space, &kept.rerun.workflow).await, clause)?,
        read(adapter.workflows(space, None, NonZeroU8::MAX).await, clause)?,
        read(adapter.revisions(space, &rerun).await, clause)?,
    ))
}

/// Returns the fifth deployment of the space, over the fourth, which prunes and retires `re-run`, and makes nothing live.
pub(super) fn retiring(kept: &Revisions) -> Deployment {
    Deployment {
        prune: true,
        changes: vec![Change::Retired {
            workflow: kept.rerun.workflow.clone(),
        }],
        ..over(4, &[])
    }
}
