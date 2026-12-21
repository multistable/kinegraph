// SPDX-License-Identifier: Apache-2.0
//! A join against the table of foundations §2.2, over every combination of the states of up to four in-edges, and a join that waits for an in-edge with no state (law L8).

use graphs::Join;
use kinegraph_machine::{EdgeState, Judgment, judge};

use crate::every;

/// The six joins, in the order of the table.
const JOINS: [Join; 6] = [
    Join::AllSuccess,
    Join::NoneFailedMinOneSuccess,
    Join::AllDone,
    Join::AnySuccess,
    Join::AnyFailed,
    Join::AllFailed,
];

/// The three states of an edge.
const STATES: [EdgeState; 3] = [EdgeState::Taken, EdgeState::NotTaken, EdgeState::Failed];

/// Returns what the page says that `join` comes to over `states`: its row of the table, and, where that does not hold, `upstream_failed` if an in-edge failed and `skipped` otherwise.
fn said(join: Join, states: &[EdgeState]) -> Judgment {
    let taken = |state: &EdgeState| *state == EdgeState::Taken;
    let failed = |state: &EdgeState| *state == EdgeState::Failed;
    let satisfied = match join {
        Join::AllSuccess => states.iter().all(taken),
        Join::NoneFailedMinOneSuccess => !states.iter().any(failed) && states.iter().any(taken),
        Join::AllDone => true,
        Join::AnySuccess => states.iter().any(taken),
        Join::AnyFailed => states.iter().any(failed),
        Join::AllFailed => !states.is_empty() && states.iter().all(failed),
    };
    match (satisfied, states.iter().any(failed)) {
        (true, _) => Judgment::Satisfied,
        (false, true) => Judgment::UpstreamFailed,
        (false, false) => Judgment::Skipped,
    }
}

/// Every join answers every combination of the states of its in-edges, as its row of the table says, and settles its node by whether an in-edge failed where it is not satisfied.
///
/// Scenario: each of the six joins over each list of up to four in-edges, each taken, not taken or failed, in each order: 121 lists, 726 answers.
///
/// Expected behavior:
/// - each answer is what the table says of the list;
/// - with no in-edge, `all_success` and `all_done` are satisfied, and the other four settle their node as `skipped`.
#[test]
fn every_join_answers_every_combination_of_up_to_four_in_edges() {
    let lists: Vec<Vec<EdgeState>> = (0..=4).flat_map(|length| every(&STATES, length)).collect();
    assert_eq!(lists.len(), 121);
    for join in JOINS {
        for states in &lists {
            let in_edges: Vec<Option<EdgeState>> = states.iter().copied().map(Some).collect();
            assert_eq!(
                judge(join, &in_edges),
                Some(said(join, states)),
                "{join:?} over {states:?}"
            );
        }
    }
    let alone = JOINS.map(|join| judge(join, &[]));
    let (satisfied, skipped) = (Some(Judgment::Satisfied), Some(Judgment::Skipped));
    assert_eq!(
        alone,
        [satisfied, skipped, satisfied, skipped, skipped, skipped]
    );
}

/// A join waits until every in-edge has a state, even where those that have one would already decide it.
///
/// Scenario: each of the six joins over each list of one to four in-edges in which at least one has no state, since its firing has not settled, and the others are taken, not taken or failed: 220 lists.
///
/// Expected behavior:
/// - no join answers, `all_done` and `any_failed` beside a failed in-edge among them.
#[test]
fn a_join_waits_while_an_in_edge_has_no_state() {
    let states = [
        None,
        Some(EdgeState::Taken),
        Some(EdgeState::NotTaken),
        Some(EdgeState::Failed),
    ];
    let lists: Vec<Vec<Option<EdgeState>>> = (1..=4)
        .flat_map(|length| every(&states, length))
        .filter(|list| list.contains(&None))
        .collect();
    assert_eq!(lists.len(), 220);
    for join in JOINS {
        for in_edges in &lists {
            assert_eq!(judge(join, in_edges), None, "{join:?} over {in_edges:?}");
        }
    }
}
