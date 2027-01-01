// SPDX-License-Identifier: Apache-2.0
//! How one call of runs' adapters answered, whichever port's it is and whichever store the adapter keeps in. The tests of each adapter take this file by its path.

use kept_live_runs::{NotBeaten, NotFired, NotHandedOut, NotRecorded, NotSettled, NotStepped};
use kept_runs::{NotKept, NotRead};

/// What one call answered, written so that the answers of every call compare as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// It answered: with a value, with the run that a key names, or with why what was asked does not stand, such as that no run is kept or that it ended.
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

impl From<NotStepped> for Answer {
    fn from(refusal: NotStepped) -> Self {
        match refusal {
            NotStepped::Unavailable => Self::Unavailable,
            NotStepped::Unreadable => Self::Unreadable,
            NotStepped::Ended | NotStepped::NotNext | NotStepped::OtherRecord => Self::Answered,
        }
    }
}

impl From<NotHandedOut> for Answer {
    fn from(refusal: NotHandedOut) -> Self {
        match refusal {
            NotHandedOut::Unavailable => Self::Unavailable,
            NotHandedOut::Unreadable => Self::Unreadable,
            NotHandedOut::Ended | NotHandedOut::NotWaiting | NotHandedOut::OtherRecord => {
                Self::Answered
            }
        }
    }
}

impl From<NotSettled> for Answer {
    fn from(refusal: NotSettled) -> Self {
        match refusal {
            NotSettled::Unavailable => Self::Unavailable,
            NotSettled::Unreadable => Self::Unreadable,
            NotSettled::Unknown | NotSettled::Ended => Self::Answered,
        }
    }
}

impl From<NotBeaten> for Answer {
    fn from(refusal: NotBeaten) -> Self {
        match refusal {
            NotBeaten::Unavailable => Self::Unavailable,
            NotBeaten::Unreadable => Self::Unreadable,
            NotBeaten::Unknown | NotBeaten::Ended => Self::Answered,
        }
    }
}

impl From<NotFired> for Answer {
    fn from(refusal: NotFired) -> Self {
        match refusal {
            NotFired::Unavailable => Self::Unavailable,
            NotFired::Unreadable => Self::Unreadable,
            NotFired::Ended | NotFired::NotSet => Self::Answered,
        }
    }
}

impl From<NotRecorded> for Answer {
    fn from(refusal: NotRecorded) -> Self {
        match refusal {
            NotRecorded::Unavailable => Self::Unavailable,
            NotRecorded::Unreadable => Self::Unreadable,
            NotRecorded::NotKept | NotRecorded::Ended => Self::Answered,
        }
    }
}
