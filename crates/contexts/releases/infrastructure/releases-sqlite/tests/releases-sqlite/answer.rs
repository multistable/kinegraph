// SPDX-License-Identifier: Apache-2.0
//! How one call of releases' adapters answered, whichever port's it is and whichever store the adapter keeps in. The tests of each adapter take this file by its path.

use kept_deployments::{NotKept, NotRead};

/// What one call answered, written so that the answers of every call compare as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// It answered: with a value, or, a keep, that it has moved.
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

impl From<deployed_spaces::NotRead> for Answer {
    fn from(not_read: deployed_spaces::NotRead) -> Self {
        match not_read {
            deployed_spaces::NotRead::Unavailable => Self::Unavailable,
            deployed_spaces::NotRead::Unreadable => Self::Unreadable,
        }
    }
}

impl From<NotKept> for Answer {
    fn from(not_kept: NotKept) -> Self {
        match not_kept {
            NotKept::Unavailable => Self::Unavailable,
            NotKept::Unreadable => Self::Unreadable,
            NotKept::Moved => Self::Answered,
        }
    }
}
