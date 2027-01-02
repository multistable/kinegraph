// SPDX-License-Identifier: Apache-2.0
//! The suite's clauses of a space in which nothing was kept, alone and beside one that keeps deployments, and of what the first deployment of a second space leaves in each: [`Clause::Empty`], [`Clause::Apart`] and [`Clause::EachSpace`].

use std::num::NonZeroU8;

use access::Space;

use super::revisions::Revisions;
use super::whole::elsewhere;
use super::{Broken, Clause, asked, number, numbers, read, same, standing, unordered};
use crate::KeptDeployments;

/// Holds that `space` is empty, by each read of the port: no last deployment, no live revision, no workflow, none of the suite's revisions kept, no live revision of any of its workflows, and no deployment numbered 1.
pub(super) async fn empty(
    adapter: &impl KeptDeployments,
    space: &Space,
    kept: &Revisions,
    clause: Clause,
) -> Result<(), Broken> {
    let live = read(adapter.live(space).await, clause)?;
    let listed = read(adapter.workflows(space, None, NonZeroU8::MAX).await, clause)?;
    let every = [&kept.orders, &kept.rerun, &kept.refunds, &kept.changed];
    let found = read(adapter.revisions(space, &asked(&every)).await, clause)?;
    let mut live_of = Vec::new();
    for revision in [&kept.orders, &kept.rerun, &kept.refunds] {
        live_of.push(read(
            adapter.live_of(space, &revision.workflow).await,
            clause,
        )?);
    }
    let first = read(adapter.deployment(space, number(1)).await, clause)?;
    same(
        &(live, listed, found, live_of, first),
        &(
            standing(None, &[]),
            Vec::new(),
            Vec::new(),
            vec![None, None, None],
            None,
        ),
        clause,
    )
}

/// Holds a first deployment in `other`, after the four of `space`, to [`Clause::EachSpace`]: in each space, what is live and which of the suite's revisions are found, that of `re-run` live in both with the texts that each was given.
pub(super) async fn each_space(
    adapter: &impl KeptDeployments,
    space: &Space,
    other: &Space,
    kept: &Revisions,
) -> Result<(), Broken> {
    let clause = Clause::EachSpace;
    let first = adapter.keep(other, &elsewhere(kept)).await;
    numbers(first, Ok(number(1)), clause)?;
    let every = asked(&[&kept.orders, &kept.rerun, &kept.refunds, &kept.changed]);
    let there = (
        read(adapter.live(other).await, clause)?,
        unordered(read(adapter.revisions(other, &every).await, clause)?),
    );
    let here = (
        read(adapter.live(space).await, clause)?,
        unordered(read(adapter.revisions(space, &every).await, clause)?),
    );
    same(
        &(there, here),
        &(
            (
                standing(Some(1), &[&kept.changed, &kept.rerun_elsewhere]),
                unordered(vec![kept.changed.clone(), kept.rerun_elsewhere.clone()]),
            ),
            (
                standing(Some(4), &[&kept.orders, &kept.rerun, &kept.refunds]),
                unordered(vec![
                    kept.orders.clone(),
                    kept.rerun.clone(),
                    kept.refunds.clone(),
                    kept.changed.clone(),
                ]),
            ),
        ),
        clause,
    )
}
