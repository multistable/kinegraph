// SPDX-License-Identifier: Apache-2.0
//! A firing's phase, and the one way in which it moves: forward (foundations §2.3, law L3).
//!
//! A firing is pending, then running or not, then settled in one of five phases, and a settled firing never changes. A move that would go back, or stay where it is, is refused, so no step can undo what an earlier one settled. So is a move from running to `skipped` or `upstream_failed`: each of those says that no work was asked for, and a running firing's work was.

/// Where a firing stands (foundations §2.3): `pending`, `running`, or one of the five settled phases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The firing waits for its work to start.
    Pending,
    /// Its work has started, and has not settled.
    Running,
    /// Its work succeeded.
    Succeeded,
    /// It failed: its work failed; or, before any work was asked for, its configuration could not be worked out or did not pass, or a guard that it reads could not be evaluated; or its run ended while it was running, with `run.ended`.
    Failed,
    /// It did no work: its join was not satisfied and no in-edge failed; its own guard was false; its run ended before it started; it is a collect whose map failed or was skipped; or it is a trigger other than the one that started its run.
    Skipped,
    /// It did no work: its join was not satisfied, and an in-edge failed.
    UpstreamFailed,
    /// It was stopped before it settled, whether its work had started or not, as a collect stops the firings of an item that it waits for no longer (foundations §2.4). It has no error.
    Cancelled,
}

/// A move of a firing's phase that is not forward, which is refused (law L3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotForward {
    /// The phase that the firing is in.
    pub from: Phase,
    /// The phase that it was to move to.
    pub to: Phase,
}

impl Phase {
    /// The seven phases, in the order of foundations §2.3.
    pub const ALL: [Self; 7] = [
        Self::Pending,
        Self::Running,
        Self::Succeeded,
        Self::Failed,
        Self::Skipped,
        Self::UpstreamFailed,
        Self::Cancelled,
    ];

    /// Returns whether the phase is one of the five settled ones, which never change.
    #[must_use]
    pub const fn is_settled(self) -> bool {
        match self {
            Self::Pending | Self::Running => false,
            Self::Succeeded
            | Self::Failed
            | Self::Skipped
            | Self::UpstreamFailed
            | Self::Cancelled => true,
        }
    }

    /// Returns the phase that a firing in this one moves to, or refuses the move where it is not forward: from pending to running or to a settled phase, and from running to `succeeded`, `failed` or `cancelled` (law L3).
    ///
    /// # Errors
    ///
    /// Returns [`NotForward`] where `to` is not ahead of this phase: a settled phase moves nowhere, no phase moves to itself or back to pending, and a running firing does not move to `skipped` or `upstream_failed`, each of which says that no work was asked for.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_machine::Phase;
    ///
    /// assert_eq!(Phase::Pending.move_to(Phase::Running), Ok(Phase::Running));
    /// assert!(Phase::Succeeded.move_to(Phase::Failed).is_err());
    /// ```
    pub const fn move_to(self, to: Self) -> Result<Self, NotForward> {
        let forward = match self {
            Self::Pending => match to {
                Self::Running
                | Self::Succeeded
                | Self::Failed
                | Self::Skipped
                | Self::UpstreamFailed
                | Self::Cancelled => true,
                Self::Pending => false,
            },
            Self::Running => match to {
                Self::Succeeded | Self::Failed | Self::Cancelled => true,
                Self::Pending | Self::Running | Self::Skipped | Self::UpstreamFailed => false,
            },
            Self::Succeeded
            | Self::Failed
            | Self::Skipped
            | Self::UpstreamFailed
            | Self::Cancelled => false,
        };
        if forward {
            Ok(to)
        } else {
            Err(NotForward { from: self, to })
        }
    }
}
