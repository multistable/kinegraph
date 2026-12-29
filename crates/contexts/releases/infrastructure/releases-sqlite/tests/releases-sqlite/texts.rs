// SPDX-License-Identifier: Apache-2.0
//! What the adapter reads back of a revision's manifests that the port's suite, whose revisions hold one manifest at most, does not hold: their places, and the texts first kept.

use std::collections::BTreeSet;

use access::Space;
use at_once::at_once;
use kept_deployments::KeptDeployments;

use crate::files::in_memory;
use crate::kept::{over, revision};

/// A revision's manifests are read back in the places that they were given in.
///
/// Scenario: a revision is kept with three manifests, given in no order of their texts, and is then asked for by its workflow and its digest.
///
/// Expected behavior:
/// - it is read back with its three manifests, in the places given.
#[test]
fn a_revisions_manifests_are_read_back_in_their_places() {
    let tables = in_memory();
    let space: Space = "shop".parse().unwrap();
    let made = revision("orders", 1, "{}", &["second", "first", "third"]);
    at_once(tables.keep(&space, &over(0, &[&made])))
        .unwrap()
        .unwrap();

    let asked = BTreeSet::from([(made.workflow.clone(), made.digest.clone())]);
    assert_eq!(
        at_once(tables.revisions(&space, &asked)),
        Some(Ok(vec![made]))
    );
}

/// A revision made live again with other manifests' texts keeps those that it was first kept with.
///
/// Scenario: a revision is kept with two manifests; a later deployment makes another revision of its workflow live; a third makes the first live again, given with its manifests written otherwise and one more.
///
/// Expected behavior:
/// - what is live is the first revision, with the two manifests' texts that it was first kept with.
#[test]
fn a_revision_made_live_again_keeps_its_first_manifests() {
    let tables = in_memory();
    let space: Space = "shop".parse().unwrap();
    let first = revision("orders", 1, "{}", &["one", "two"]);
    let other = revision("orders", 2, "{}", &[]);
    let again = revision("orders", 1, "{}", &["one ", "two ", "three"]);
    for (after, made) in [(0, &first), (1, &other), (2, &again)] {
        at_once(tables.keep(&space, &over(after, &[made])))
            .unwrap()
            .unwrap();
    }

    let live = at_once(tables.live(&space)).unwrap().unwrap();
    assert_eq!(live.revisions, vec![first]);
}
