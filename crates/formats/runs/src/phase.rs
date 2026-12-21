// SPDX-License-Identifier: Apache-2.0
//! A firing's phase (foundations §2.3): pending, then running or not, then settled in one of five phases, and a settled firing never changes. How a phase moves is the machine's (law L3).
//!
//! A phase is written as the page writes it, such as `upstream_failed`, and read back as written; a phase that the build does not know is refused.

use serde::{Deserialize, Serialize};

/// Where a firing stands (foundations §2.3): `pending`, `running`, or one of the five settled phases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// The firing waits for its work to start.
    Pending,
    /// Its work has started, and has not settled.
    Running,
    /// Its work succeeded.
    Succeeded,
    /// It failed: its work failed; or, before any work was asked for, its configuration could not be worked out or did not pass, or a guard that it reads could not be evaluated; or its run ended while it was running, with `run.ended`.
    Failed,
    /// It did no work: its join was not satisfied and no in-edge failed; its own guard was false; its run ended before it started; it is a collect whose map did not succeed; or it is a trigger other than the one that started its run.
    Skipped,
    /// It did no work: its join was not satisfied, and an in-edge failed.
    UpstreamFailed,
    /// It was stopped before it settled, whether its work had started or not, as a collect stops the firings of an item that it waits for no longer (foundations §2.4). It has no error.
    Cancelled,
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
}
