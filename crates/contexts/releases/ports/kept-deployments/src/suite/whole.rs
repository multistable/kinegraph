// SPDX-License-Identifier: Apache-2.0
//! The suite's clause [`Clause::Whole`]: each deployment that the suite kept, read back whole by its number.

use std::num::NonZeroU32;

use access::Space;

use super::retired::retiring;
use super::revisions::Revisions;
use super::{Broken, Clause, number, over, read, same};
use crate::{Deployment, KeptDeployments};

/// Holds each deployment that the suite kept to [`Clause::Whole`]: the five of `space` and the one of `other`, each read back by its number, and none past the last of each space.
pub(super) async fn whole(
    adapter: &impl KeptDeployments,
    space: &Space,
    other: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let clause = Clause::Whole;
    let mut read_back = Vec::new();
    let mut expected = Vec::new();
    for (in_space, at, deployment) in kept_by_the_suite(space, other, kept) {
        read_back.push(read(
            adapter.deployment(in_space, number(at)).await,
            clause,
        )?);
        expected.push(Some(whole_of(&deployment, number(at))));
    }
    for (in_space, past) in [(space, 6), (other, 2)] {
        read_back.push(read(
            adapter.deployment(in_space, number(past)).await,
            clause,
        )?);
        expected.push(None);
    }
    same(&read_back, &expected, clause)
}

/// Returns each deployment that the suite keeps, with its space and its number, in the order kept.
fn kept_by_the_suite<'s>(
    space: &'s Space,
    other: &'s Space,
    kept: &Revisions,
) -> Vec<(&'s Space, u32, Deployment)> {
    vec![
        (
            space,
            1,
            over(0, &[&kept.refunds, &kept.orders, &kept.rerun]),
        ),
        (space, 2, over(1, &[])),
        (space, 3, over(2, &[&kept.changed])),
        (space, 4, over(3, &[&kept.orders_again])),
        (other, 1, over(0, &[&kept.changed])),
        (space, 5, retiring(kept)),
    ]
}

/// Returns `deployment` as it is read back under `number`.
fn whole_of(deployment: &Deployment, number: NonZeroU32) -> releases::Deployment {
    releases::Deployment {
        number,
        made_by: deployment.made_by.clone(),
        made_at: deployment.made_at,
        prune: deployment.prune,
        labels: deployment.labels.clone(),
        evidence: deployment.evidence.clone(),
        changes: deployment.changes.clone(),
    }
}
