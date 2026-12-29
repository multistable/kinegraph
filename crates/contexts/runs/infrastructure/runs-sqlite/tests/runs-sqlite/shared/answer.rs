// SPDX-License-Identifier: Apache-2.0
//! How one call of runs' adapters answered, whichever port's it is and whichever store the adapter keeps in. The tests of each adapter take this file by its path.

use kept_runs::{NotKept, NotRead};

/// What one call answered, written so that the answers of every call compare as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// It answered: with a value, with the run that a key names, or that no run is kept or that it ended.
    Answered,
    /// It answered that it is unavailable.
    Unavailable,
    /// It answered that what it keeps cannot be read.
    Unreadable,
}

impl From<NotRead> for Answer {
    fn from(not_read: NotRead) -> Self {
        match not_read {
            NotRead::Unavailable => Self::Unavailable,
            NotRead::Unreadable => Self::Unreadable,
        }
    }
}

impl From<NotKept> for Answer {
    fn from(not_kept: NotKept) -> Self {
        match not_kept {
            NotKept::Unavailable => Self::Unavailable,
            NotKept::Unreadable => Self::Unreadable,
            NotKept::NoRun | NotKept::Ended => Self::Answered,
        }
    }
}
