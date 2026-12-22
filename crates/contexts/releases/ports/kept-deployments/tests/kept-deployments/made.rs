// SPDX-License-Identifier: Apache-2.0
//! The revisions that the suite keeps are named as deployments name them, so a deployment makes each again from its texts, where today's build takes them.

use std::slice;

use at_once::at_once;
use kinegraph_deployments::{Given, Kept, Live, Stated, Unmade, deploy};
use kinegraph_kept_deployments::{KeptDeployments, suite};
use kinegraph_releases::Refusal;

use crate::keeping::Keeping;

/// Returns what a deployment that states `kept` by its digest is given.
#[cfg(test)]
fn stated(kept: &Kept) -> Given {
    Given {
        stated: vec![Stated::Revision {
            workflow: kept.workflow.clone(),
            revision: kept.digest.as_str().to_owned(),
        }],
        manifests: Vec::new(),
    }
}

/// A revision that the suite left live, stated by its digest, is made again under that digest where its texts are taken, and refused at `alone` where a manifest's text is no JSON.
///
/// Scenario: the suite is run over an adapter that keeps in memory; then each revision live in its space after it, `orders`, `re-run` and `refunds`, whose manifest's text is no JSON, is stated by its digest over an empty space, beside the revision as it was read back.
///
/// Expected behavior:
/// - `orders` and `re-run` are each made, with the digest that it was kept by;
/// - `refunds` is refused at `alone`: its manifest is left out, so its document is refused at the node that names its kind.
#[test]
fn a_revision_read_back_is_made_again_under_its_digest() {
    let keeping = Keeping::default();
    let (space, other) = ("shop".parse().unwrap(), "audit".parse().unwrap());
    assert_eq!(at_once(suite(&keeping, &space, &other)), Some(Ok(())));
    let live = at_once(keeping.live(&space)).unwrap().unwrap();
    let [orders, rerun, refunds] = live.revisions.as_slice() else {
        panic!("{live:?}")
    };

    let refused = deploy(&stated(refunds), &Live::default(), slice::from_ref(refunds));

    for kept in [orders, rerun] {
        let made = deploy(&stated(kept), &Live::default(), slice::from_ref(kept));
        assert_eq!(
            made.map(|made| made
                .revisions()
                .iter()
                .map(|revision| revision.digest().clone())
                .collect::<Vec<_>>()),
            Ok(vec![kept.digest.clone()]),
            "{}",
            kept.workflow.0
        );
    }
    assert!(
        matches!(refused, Err(Unmade::Refused(Refusal::Alone { reasons: _ }))),
        "{refused:?}"
    );
}
