// SPDX-License-Identifier: Apache-2.0
//! The one way in which a firing's phase moves: forward (foundations §2.3, law L3). The phases themselves are runs' [`Phase`].
//!
//! A firing is pending, then running or not, then settled in one of five phases, and a settled firing never changes. Every move of a phase that a step makes goes through [`move_phase`], by `advance`, which leaves a firing where it is where the move is not forward. The start makes firings and moves none. A move that would go back, or stay where it is, is refused, so no step can undo what an earlier one settled. So is a move from running to `skipped` or `upstream_failed`: each of those says that no work was asked for, and a running firing's work was.

use runs::{Phase, Reached};

/// A move of a firing's phase that is not forward, which is refused (law L3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotForward {
    /// The phase that the firing is in.
    pub from: Phase,
    /// The phase that it was to move to.
    pub to: Phase,
}

/// Returns the phase that a firing in phase `from` moves to, or refuses the move where it is not forward: from pending to running or to a settled phase, and from running to `succeeded`, `failed` or `cancelled` (law L3).
///
/// # Errors
///
/// Returns [`NotForward`] where `to` is not ahead of `from`: a settled phase moves nowhere, no phase moves to itself or back to pending, and a running firing does not move to `skipped` or `upstream_failed`, each of which says that no work was asked for.
///
/// # Examples
///
/// ```
/// use kinegraph_machine::move_phase;
/// use runs::Phase;
///
/// assert_eq!(move_phase(Phase::Pending, Phase::Running), Ok(Phase::Running));
/// assert!(move_phase(Phase::Succeeded, Phase::Failed).is_err());
/// ```
pub const fn move_phase(from: Phase, to: Phase) -> Result<Phase, NotForward> {
    let forward = match from {
        Phase::Pending => match to {
            Phase::Running
            | Phase::Succeeded
            | Phase::Failed
            | Phase::Skipped
            | Phase::UpstreamFailed
            | Phase::Cancelled => true,
            Phase::Pending => false,
        },
        Phase::Running => match to {
            Phase::Succeeded | Phase::Failed | Phase::Cancelled => true,
            Phase::Pending | Phase::Running | Phase::Skipped | Phase::UpstreamFailed => false,
        },
        Phase::Succeeded
        | Phase::Failed
        | Phase::Skipped
        | Phase::UpstreamFailed
        | Phase::Cancelled => false,
    };
    if forward {
        Ok(to)
    } else {
        Err(NotForward { from, to })
    }
}

/// Moves the firing at `reached` to `to` where [`move_phase`] lets its phase go forward, and leaves it where it is otherwise; returns whether it moved. Every move of a phase that a step makes goes through it, so a settled firing stays as it is.
pub(crate) fn advance(reached: &mut Reached, to: Reached) -> bool {
    let moved = move_phase(reached.phase(), to.phase()).is_ok();
    if moved {
        *reached = to;
    }
    moved
}

#[cfg(test)]
mod tests {
    use graphs::Name;
    use runs::Reached;

    use super::advance;
    use crate::errors;

    /// `advance` moves a firing only where `move_phase` lets its phase go forward: a settled firing asked to move stays exactly as it was, and `advance` answers that it did not move.
    ///
    /// Scenario: a skipped firing is asked to move to succeeded; a failed one, with `run.stalled`, to skipped; and a pending one to skipped.
    ///
    /// Expected behavior:
    /// - the skipped firing is still skipped, and `advance` answers false;
    /// - the failed firing is still failed with the same error, and `advance` answers false;
    /// - the pending firing is skipped, and `advance` answers true.
    #[test]
    fn a_firing_moves_only_where_its_phase_goes_forward() {
        let mut skipped = Reached::Skipped;
        let succeeded = Reached::Succeeded {
            active: [Name("main".to_owned())].into(),
        };
        assert!(!advance(&mut skipped, succeeded));
        assert_eq!(skipped, Reached::Skipped);
        let failed = Reached::Failed {
            error: errors::stalled(&[]),
        };
        let mut moved = failed.clone();
        assert!(!advance(&mut moved, Reached::Skipped));
        assert_eq!(moved, failed);
        let mut pending = Reached::Pending;
        assert!(advance(&mut pending, Reached::Skipped));
        assert_eq!(pending, Reached::Skipped);
    }
}
