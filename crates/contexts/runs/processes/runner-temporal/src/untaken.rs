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
    /// The run has ended, a write of its record, or a start or a cancel of a mounted process's program, is not answered, and nothing is open that answers it.
    AnswerLost,
    /// The answer of a write of the record cannot be read.
    WriteUnread,
    /// A timer was cancelled, which the program never asks.
    TimerCancelled,
    /// A job's argument cannot be written.
    JobUnwritten,
    /// How an activity ended cannot be read.
    EndUnread,
    /// Temporal refused the start of a mounted process's program, as where one of its id is there, live or ended, while the run takes occurrences: once it takes none, the refusal is an answer that the program's end waits for.
    NotMounted,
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
            Self::AnswerLost => "an answer that its end waits for is lost",
            Self::WriteUnread => "a write of its record cannot be read",
            Self::TimerCancelled => "a timer of its is cancelled",
            Self::JobUnwritten => "a job's argument cannot be written",
            Self::EndUnread => "an activity's end cannot be read",
            Self::NotMounted => "Temporal refuses the start of a mounted process's program",
        }
    }
}
