// SPDX-License-Identifier: Apache-2.0
//! Why a run's program does not go on (Temporal runner §8): what it was handed cannot be read, or the machine refuses an occurrence. The program then fails its task, with no command in it, and the run waits for a build that takes it.

/// Why a run's program does not go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Untaken {
    /// Its argument names no run.
    NoRunNamed,
    /// The reading of its start cannot be read.
    StartUnread,
    /// The machine refuses an occurrence.
    Refused,
    /// Temporal gives no time for an occurrence.
    NoTime,
    /// Nothing is open, and the run has not ended.
    NothingOpen,
    /// A write of the record was asked for, and nothing is open that answers it.
    WriteLost,
    /// The answer of a write of the record cannot be read.
    WriteUnread,
    /// A timer was cancelled, which the program never asks.
    TimerCancelled,
    /// A job's argument cannot be written.
    JobUnwritten,
    /// How an activity ended cannot be read.
    EndUnread,
    /// An activity's outcome cannot be read.
    OutcomeUnread,
}

impl Untaken {
    /// Returns what the server's line says of it.
    pub(crate) const fn says(self) -> &'static str {
        match self {
            Self::NoRunNamed => "its argument names no run",
            Self::StartUnread => "its start's reading cannot be read",
            Self::Refused => "the machine refuses its occurrence",
            Self::NoTime => "Temporal gives no time for it",
            Self::NothingOpen => "nothing is open for it",
            Self::WriteLost => "a write of its record is lost",
            Self::WriteUnread => "a write of its record cannot be read",
            Self::TimerCancelled => "a timer of its is cancelled",
            Self::JobUnwritten => "a job's argument cannot be written",
            Self::EndUnread => "an activity's end cannot be read",
            Self::OutcomeUnread => "an activity's outcome cannot be read",
        }
    }
}
