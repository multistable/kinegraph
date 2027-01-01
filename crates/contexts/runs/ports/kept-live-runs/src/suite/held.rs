// SPDX-License-Identifier: Apache-2.0
//! How the suite holds what an adapter gave to a clause: each answer and each read compared whole with what the clause says, and an answer that the store did not serve, or could not read, as how the clause broke.

use kept_runs::NotKept;

use super::{Broken, Clause};
use crate::{NotBeaten, NotFired, NotHandedOut, NotRead, NotRecorded, NotSettled, NotStepped};

/// A refusal of the port, or of `KeptRuns`, of which two cases say that the store did not serve the call or could not read what it holds.
pub(super) trait Refusal: PartialEq {
    /// Returns how the clause broke where the refusal is one of those two; none where it is one that a clause may expect.
    fn broke(&self, clause: Clause) -> Option<Broken>;
}

impl Refusal for NotRead {
    fn broke(&self, clause: Clause) -> Option<Broken> {
        match self {
            Self::Unavailable => Some(Broken::Unavailable(clause)),
            Self::Unreadable => Some(Broken::Unreadable(clause)),
        }
    }
}

impl Refusal for NotStepped {
    fn broke(&self, clause: Clause) -> Option<Broken> {
        match self {
            Self::Unavailable => Some(Broken::Unavailable(clause)),
            Self::Unreadable => Some(Broken::Unreadable(clause)),
            Self::Ended | Self::NotNext | Self::OtherRecord => None,
        }
    }
}

impl Refusal for NotSettled {
    fn broke(&self, clause: Clause) -> Option<Broken> {
        match self {
            Self::Unavailable => Some(Broken::Unavailable(clause)),
            Self::Unreadable => Some(Broken::Unreadable(clause)),
            Self::Unknown | Self::Ended => None,
        }
    }
}

impl Refusal for NotFired {
    fn broke(&self, clause: Clause) -> Option<Broken> {
        match self {
            Self::Unavailable => Some(Broken::Unavailable(clause)),
            Self::Unreadable => Some(Broken::Unreadable(clause)),
            Self::Ended | Self::NotSet => None,
        }
    }
}

impl Refusal for NotRecorded {
    fn broke(&self, clause: Clause) -> Option<Broken> {
        match self {
            Self::Unavailable => Some(Broken::Unavailable(clause)),
            Self::Unreadable => Some(Broken::Unreadable(clause)),
            Self::NotKept | Self::Ended => None,
        }
    }
}

impl Refusal for NotHandedOut {
    fn broke(&self, clause: Clause) -> Option<Broken> {
        match self {
            Self::Unavailable => Some(Broken::Unavailable(clause)),
            Self::Unreadable => Some(Broken::Unreadable(clause)),
            Self::Ended | Self::NotWaiting | Self::OtherRecord => None,
        }
    }
}

impl Refusal for NotBeaten {
    fn broke(&self, clause: Clause) -> Option<Broken> {
        match self {
            Self::Unavailable => Some(Broken::Unavailable(clause)),
            Self::Unreadable => Some(Broken::Unreadable(clause)),
            Self::Unknown | Self::Ended => None,
        }
    }
}

impl Refusal for NotKept {
    fn broke(&self, clause: Clause) -> Option<Broken> {
        match self {
            Self::Unavailable => Some(Broken::Unavailable(clause)),
            Self::Unreadable => Some(Broken::Unreadable(clause)),
            Self::NoRun | Self::Ended => None,
        }
    }
}

/// Returns what was read, or how the clause broke where it was not read.
pub(super) fn read<T, R: Refusal>(answer: Result<T, R>, clause: Clause) -> Result<T, Broken> {
    answer.map_err(|not_read| not_read.broke(clause).unwrap_or(Broken::Unequal(clause)))
}

/// Holds that a call was answered as `expected` says, at `clause`, where the store served it.
pub(super) fn answers<T: PartialEq, R: Refusal>(
    answer: Result<T, R>,
    expected: &Result<T, R>,
    clause: Clause,
) -> Result<(), Broken> {
    match answer {
        Err(refusal) => match refusal.broke(clause) {
            Some(broken) => Err(broken),
            None => same(&Err(refusal), expected, clause),
        },
        Ok(value) => same(&Ok(value), expected, clause),
    }
}

/// Returns `Ok(())` where what was read is what the clause says, or the clause broken.
pub(super) fn same<T: PartialEq>(read: &T, expected: &T, clause: Clause) -> Result<(), Broken> {
    if read == expected {
        Ok(())
    } else {
        Err(Broken::Unequal(clause))
    }
}

/// Returns what the suite made, or the clause broken where it could not make it, which no adapter causes.
pub(super) fn built<T>(made: Option<T>, clause: Clause) -> Result<T, Broken> {
    made.ok_or(Broken::Unequal(clause))
}
