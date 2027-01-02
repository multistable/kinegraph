// SPDX-License-Identifier: Apache-2.0
//! The suite's clause [`Clause::Whole`]: each deployment that the suite kept, read back whole by its number.

use std::num::NonZeroU32;

use access::Space;
use serde_json::json;

use super::retired::retiring;
use super::revisions::Revisions;
use super::{Broken, Clause, changing, labelled, made_at, number, object, over, read, same};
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
        (space, 3, changing(kept)),
        (space, 4, over(3, &[&kept.orders_again])),
        (other, 1, elsewhere(kept)),
        (space, 5, retiring(kept)),
    ]
}

/// Returns the one deployment of the other space, over none, which makes the later revision of `orders` and the revision of `re-run` live, both workflows of the first space too, the revision of `re-run` with texts of its own.
///
/// Everything of it that is read back is its own: no deployment of the first space has its principal, its instant, its evidence or its two labels, one of a name that the first space's first deployment has; it pruned, where the first space's deployment of the same number, 1, did not; and it has two changes where that one has three, and its change of `orders` is of `changed`, with what differs, where that one added `orders`. A port judges no change, so it keeps one of `changed` in a space where nothing was live.
pub(super) fn elsewhere(kept: &Revisions) -> Deployment {
    Deployment {
        made_by: "listed:auditor".to_owned(),
        made_at: made_at(60),
        prune: true,
        labels: labelled(&[("commit", "9be1d02"), ("team", "audit")]),
        evidence: object(json!({"audited": ["orders", "re-run"]})),
        live: vec![kept.changed.clone(), kept.rerun_elsewhere.clone()],
        changes: [
            changing(kept).changes,
            over(0, &[&kept.rerun_elsewhere]).changes,
        ]
        .concat(),
        ..over(0, &[])
    }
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
