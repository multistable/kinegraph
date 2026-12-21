// SPDX-License-Identifier: Apache-2.0
//! A join against the table of foundations §2.2: rows written out from the page, every combination of the states of up to four in-edges, and a join that waits for an in-edge with no state (law L8).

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

/// Each join judges the rows written out by hand from the table, chosen so that each tells its join from the others.
///
/// Scenario: each of the six joins over four lists of in-edges, and `all_failed` over six, each list with the judgment that the page gives it, such as `all_success` over one taken and one not taken.
///
/// Expected behavior:
/// - each judgment is the one written beside its list: `all_success` over one taken and one not taken is skipped, where `none_failed_min_one_success` is satisfied.
#[test]
fn each_join_judges_the_rows_written_out_from_the_page() {
    use EdgeState::{Failed as F, NotTaken as N, Taken as T};
    use Judgment::{Satisfied, Skipped, UpstreamFailed};
    let rows: [(Join, &[EdgeState], Judgment); 26] = [
        (Join::AllSuccess, &[T, T], Satisfied),
        (Join::AllSuccess, &[T, N], Skipped),
        (Join::AllSuccess, &[T, F], UpstreamFailed),
        (Join::AllSuccess, &[], Satisfied),
        (Join::NoneFailedMinOneSuccess, &[T, N], Satisfied),
        (Join::NoneFailedMinOneSuccess, &[N, N], Skipped),
        (Join::NoneFailedMinOneSuccess, &[T, F], UpstreamFailed),
        (Join::NoneFailedMinOneSuccess, &[], Skipped),
        (Join::AllDone, &[F, F], Satisfied),
        (Join::AllDone, &[N], Satisfied),
        (Join::AllDone, &[T, F], Satisfied),
        (Join::AllDone, &[], Satisfied),
        (Join::AnySuccess, &[T, F], Satisfied),
        (Join::AnySuccess, &[N, F], UpstreamFailed),
        (Join::AnySuccess, &[N, N], Skipped),
        (Join::AnySuccess, &[], Skipped),
        (Join::AnyFailed, &[T, F], Satisfied),
        (Join::AnyFailed, &[T, N], Skipped),
        (Join::AnyFailed, &[T, T], Skipped),
        (Join::AnyFailed, &[], Skipped),
        (Join::AllFailed, &[F, F], Satisfied),
        (Join::AllFailed, &[F], Satisfied),
        (Join::AllFailed, &[T, F], UpstreamFailed),
        (Join::AllFailed, &[N, F], UpstreamFailed),
        (Join::AllFailed, &[N], Skipped),
        (Join::AllFailed, &[], Skipped),
    ];
    for (join, states, judgment) in rows {
        let in_edges: Vec<Option<EdgeState>> = states.iter().copied().map(Some).collect();
        assert_eq!(
            judge(join, &in_edges),
            Some(judgment),
            "{join:?} over {states:?}"
        );
    }
}

/// Every join judges every combination of the states of its in-edges, as its row of the table says, and settles its node by whether an in-edge failed where it is not satisfied.
///
/// Scenario: each of the six joins over each list of up to four in-edges, each taken, not taken or failed, in each order: 121 lists, 726 judgments.
///
/// Expected behavior:
/// - each judgment is what the table says of the list;
/// - with no in-edge, `all_success` and `all_done` are satisfied, and the other four settle their node as `skipped`.
#[test]
fn every_join_judges_every_combination_of_up_to_four_in_edges() {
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
/// - no join judges, `all_done` and `any_failed` beside a failed in-edge among them.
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
