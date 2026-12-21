// SPDX-License-Identifier: Apache-2.0
//! What a node's join comes to, from the states of its in-edges (foundations §2.2, law L8).
//!
//! The [`Judgment`] depends on one state for each in-edge and on nothing else, and every combination of states has one. It waits until every in-edge has a state, so an in-edge whose firing has not settled is never read as one that was not taken.

use graphs::Join;

use crate::EdgeState;

/// What a node's join comes to once every in-edge has a state (foundations §2.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judgment {
    /// The join is satisfied, and the node's own guard is read next.
    Satisfied,
    /// The join is not satisfied and no in-edge failed: the node settles as `skipped`.
    Skipped,
    /// The join is not satisfied and an in-edge failed: the node settles as `upstream_failed`.
    UpstreamFailed,
}

/// Returns what `join` comes to over the state of each in-edge of its node, or none while an in-edge has no state, since a join waits until every in-edge that it reads has settled.
///
/// # Examples
///
/// ```
/// use graphs::Join;
/// use kinegraph_machine::{EdgeState, Judgment, judge};
///
/// let one_failed = [Some(EdgeState::Taken), Some(EdgeState::Failed)];
/// assert_eq!(judge(Join::AllSuccess, &one_failed), Some(Judgment::UpstreamFailed));
/// assert_eq!(judge(Join::AllDone, &one_failed), Some(Judgment::Satisfied));
/// assert_eq!(judge(Join::AllDone, &[Some(EdgeState::Taken), None]), None);
/// ```
#[must_use]
pub fn judge(join: Join, in_edges: &[Option<EdgeState>]) -> Option<Judgment> {
    let states = in_edges.iter().copied().collect::<Option<Vec<_>>>()?;
    let count = |state| states.iter().filter(|&&each| each == state).count();
    let (taken, failed, every) = (
        count(EdgeState::Taken),
        count(EdgeState::Failed),
        states.len(),
    );
    // The table of foundations §2.2: when each join is satisfied.
    let satisfied = match join {
        Join::AllSuccess => taken == every,
        Join::NoneFailedMinOneSuccess => failed == 0 && taken > 0,
        Join::AllDone => true,
        Join::AnySuccess => taken > 0,
        Join::AnyFailed => failed > 0,
        Join::AllFailed => every > 0 && failed == every,
    };
    Some(match (satisfied, failed) {
        (true, _) => Judgment::Satisfied,
        (false, 0) => Judgment::Skipped,
        (false, _) => Judgment::UpstreamFailed,
    })
}
