// SPDX-License-Identifier: Apache-2.0
//! What the adapter reads back of a revision's manifests that the port's suite, whose revisions hold one manifest at most, does not hold: their places, and the texts first kept.

use std::collections::BTreeSet;

use kept_deployments::KeptDeployments;

use crate::kept::{over, revision};
use crate::place::{database, run};
use crate::store::{shop, store};

/// The manifests of each revision of a deployment are read back with it, in the places that they were given in.
///
/// Scenario: a deployment keeps a revision of `orders` with three manifests, given in no order of their texts, one of `audit` with none, and one of `refunds` with one; the three are asked for by their workflows and digests, and what is live is asked.
///
/// Expected behavior:
/// - each is read back both ways with its own manifests, in the places given.
#[test]
fn a_revisions_manifests_are_read_back_in_their_places() {
    let Some(place) = database("places") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let made = [
            revision("audit", 1, "{}", &[]),
            revision("orders", 2, "{}", &["second", "first", "third"]),
            revision("refunds", 3, "{}", &["other"]),
        ];
        tables
            .keep(&shop(), &over(0, &made.each_ref()))
            .await
            .unwrap();

        let asked: BTreeSet<_> = (made.iter())
            .map(|kept| (kept.workflow.clone(), kept.digest.clone()))
            .collect();
        let mut found = tables.revisions(&shop(), &asked).await.unwrap();
        found.sort_by(|one, other| one.workflow.cmp(&other.workflow));
        let live = tables.live(&shop()).await.unwrap().revisions;
        assert_eq!((found, live), (made.to_vec(), made.to_vec()));
    });
}

/// A revision made live again with other manifests' texts keeps those that it was first kept with.
///
/// Scenario: a revision is kept with two manifests; a second deployment makes another revision of its workflow live; a third makes the first live again, given with its manifests written otherwise and one more.
///
/// Expected behavior:
/// - what is live is the first revision, with the two manifests' texts that it was first kept with.
#[test]
fn a_revision_made_live_again_keeps_its_first_manifests() {
    let Some(place) = database("again") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let first = revision("orders", 1, "{}", &["one", "two"]);
        let other = revision("orders", 2, "{}", &[]);
        let again = revision("orders", 1, "{}", &["one ", "two ", "three"]);
        for (after, made) in [(0, &first), (1, &other), (2, &again)] {
            tables.keep(&shop(), &over(after, &[made])).await.unwrap();
        }

        let live = tables.live(&shop()).await.unwrap();
        assert_eq!(live.revisions, vec![first]);
    });
}
