// SPDX-License-Identifier: Apache-2.0
//! What a step leaves that could fire, over the generated cases of [`cases`](super::cases): nothing. What may fire is worked out from the state (foundations, statement 6), and a step fires it all, so the next one fires only what its own occurrence makes ready, which is under a message's own tag alone where that occurrence is a message.

use std::cell::RefCell;
use std::collections::BTreeSet;

use kinegraph_machine::root_tag;
use proptest::prop_assert;
use proptest::test_runner::TestRunner;
use runs::{Firing, MessageReply, Phase, State};

use super::cases::{Case, cases, steps};

/// Returns whether an in-edge of the node of `firing` has no state in the run of `state`, so that the node's join cannot judge (foundations §2.2): it reads a firing that has not settled, the one of a node of the root region, or under the tag of `firing` that of a node of the tag's region, by the regions worked out from the document's edges. An edge that reads no firing has a state: it leaves a receive, or a node that has no firing under the tag (foundations §2.1).
fn waits(case: &Case, state: &State, firing: &Firing) -> bool {
    case.graph.in_edges(&firing.node).any(|edge| {
        let read = Firing {
            node: edge.from().clone(),
            tag: if case.regions.root.contains(&edge.from().0) {
                root_tag()
            } else {
                firing.tag.clone()
            },
        };
        (state.firings.get(&read)).is_some_and(|reached| !reached.phase().is_settled())
    })
}

/// A step leaves no firing pending that a join can judge, under any tag: each node that could fire has fired, or settled without (foundations, statement 6).
///
/// Scenario: 256 generated cases, in which messages arrive while nodes wait under the root tag and under the tags of other messages; the state after each step.
///
/// Expected behavior:
/// - of each firing that is pending, an in-edge reads a firing that has not settled;
/// - over the cases, firings were pending under the root tag and under a message's, and under another message's as a message was admitted.
#[test]
fn a_step_leaves_no_firing_that_a_join_can_judge() {
    let seen = RefCell::new(BTreeSet::new());
    TestRunner::default()
        .run(&cases(), |case| {
            let all = steps(&case.graph, &case.occurrences, None);
            for (before, stepped) in &all {
                let state = &stepped.state;
                for firing in pending(state) {
                    prop_assert!(waits(&case, state, firing), "{firing:?}");
                    seen.borrow_mut().insert(if firing.tag == root_tag() {
                        "under the root tag"
                    } else {
                        "under a message's tag"
                    });
                }
                let waited =
                    (before.iter().flat_map(pending)).any(|firing| firing.tag != root_tag());
                if waited && stepped.message == Some(MessageReply::Admitted) {
                    (seen.borrow_mut()).insert("under another message's tag as one was admitted");
                }
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(
        seen.into_inner(),
        BTreeSet::from([
            "under the root tag",
            "under a message's tag",
            "under another message's tag as one was admitted"
        ])
    );
}

/// Returns the firings of the run of `state` that are pending.
fn pending(state: &State) -> impl Iterator<Item = &Firing> {
    (state.firings.iter())
        .filter(|(_, reached)| reached.phase() == Phase::Pending)
        .map(|(firing, _)| firing)
}
