// SPDX-License-Identifier: Apache-2.0
//! The suite's clause [`Clause::Retired`]: a fifth deployment of the space, which prunes and retires `re-run`, live in the other space too.

use std::num::NonZeroU8;

use access::Space;
use releases::{Change, Workflow};

use super::revisions::Revisions;
use super::{Broken, Clause, asked, number, numbers, over, read, same, standing, workflow};
use crate::{Deployment, KeptDeployments};

/// Holds a fifth deployment in `space`, which prunes and retires `re-run`, to [`Clause::Retired`], and that `other`, where `re-run` is live too, stands as it stood.
pub(super) async fn retired(
    adapter: &impl KeptDeployments,
    space: &Space,
    other: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let clause = Clause::Retired;
    let fifth = adapter.keep(space, &retiring(kept)).await;
    numbers(fifth, Ok(number(5)), clause)?;
    let live = read(adapter.live(space).await, clause)?;
    let of_rerun = read(adapter.live_of(space, &kept.rerun.workflow).await, clause)?;
    let listed = read(adapter.workflows(space, None, NonZeroU8::MAX).await, clause)?;
    let found = read(
        adapter.revisions(space, &asked(&[&kept.rerun])).await,
        clause,
    )?;
    let elsewhere = read(adapter.live(other).await, clause)?;
    same(
        &(live, of_rerun, listed, found, elsewhere),
        &(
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
            standing(Some(1), &[&kept.changed, &kept.rerun]),
        ),
        clause,
    )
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
