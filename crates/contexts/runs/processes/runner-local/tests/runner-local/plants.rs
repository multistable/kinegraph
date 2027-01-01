// SPDX-License-Identifier: Apache-2.0
//! What the store's wrapper (`kept.rs`) is told and notes: the methods of the two ports, each by its name in [`Method`]; an answer planted at a call of one, [`Plant`], which panics where it is planted at a method that does not give it; where the server is ended at a write, [`Ending`]; and a write that the tables kept, [`Written`].

use std::num::NonZeroU64;

use graphs::Digest;
use kept_live_runs::{
    NotBeaten, NotFired, NotHandedOut, NotRecorded, NotSettled, NotStepped, StepWrite, Write,
};
use kept_runs::NotRead;
use runs::{Command, RunId};

/// A method of the two ports that the wrapper adapts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Method {
    /// `KeptRuns::named`.
    Named,
    /// `KeptRuns::start`.
    Start,
    /// `KeptRuns::parts`.
    Parts,
    /// `KeptRuns::write`.
    Write,
    /// `KeptLiveRuns::live`.
    Live,
    /// `KeptLiveRuns::occurrences`.
    Occurrences,
    /// `KeptLiveRuns::step`.
    Step,
    /// `KeptLiveRuns::record_settled`.
    RecordSettled,
    /// `KeptLiveRuns::record_fired`.
    RecordFired,
    /// `KeptLiveRuns::record_message`.
    RecordMessage,
    /// `KeptLiveRuns::timers`.
    Timers,
    /// `KeptLiveRuns::ready_attempts`.
    ReadyAttempts,
    /// `KeptLiveRuns::attempt`.
    Attempt,
    /// `KeptLiveRuns::hand_out`.
    HandOut,
    /// `KeptLiveRuns::beat`.
    Beat,
    /// `KeptLiveRuns::limits`.
    Limits,
}

/// Panics, naming `plant` and `method`: a test planted at `method` what it does not give, which would else read as a call with nothing planted.
pub(crate) fn misplanted(method: Method, plant: &Plant) -> ! {
    panic!("{plant:?} is not planted at {method:?}")
}

/// An answer that the wrapper gives at a call in place of the tables', or a change that it makes to theirs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Plant {
    /// A step's refusal, with nothing of the step kept.
    Stepped(NotStepped),
    /// A hand-out's refusal, with nothing of it kept.
    HandedOut(NotHandedOut),
    /// A timer's firing's refusal, with nothing of it recorded.
    Fired(NotFired),
    /// A settlement's refusal, with nothing of it recorded.
    Settled(NotSettled),
    /// A message's refusal, with nothing of it recorded.
    Messaged(NotRecorded),
    /// A read that is not read: of the port of the live runs, or of a record's parts.
    Unread(NotRead),
    /// A record's parts whose first part's text is a list, so that they are read as no record.
    PartsDamaged,
    /// A record's parts in whose texts the digest `was` is written `named`, so that the record names another revision.
    RevisionNamed {
        /// The digest of the revision that the record names.
        was: Digest,
        /// The digest that it names in its place.
        named: Digest,
    },
    /// A run's occurrences without the start's `started`, its first.
    StartedDropped,
    /// A beat's refusal, with nothing of it written.
    Beaten(NotBeaten),
    /// A record's parts with no part of a firing, so that the record does not hold, as waiting to be handed out, an attempt that the store keeps as ready.
    FiringsLeftOut,
    /// An answer that is lost: the tables keep the write, a step, a hand-out, a settlement, a timer's firing or a message, and the call is answered `Unavailable`.
    AnswerLost,
}

/// Where the server is ended by force at a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ending {
    /// Before the write reaches the tables, which keep nothing of it.
    Before,
    /// After the tables kept the write, before it is answered.
    After,
}

/// A write that the tables kept.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Written {
    /// The write's method: [`Method::Step`], [`Method::HandOut`], [`Method::RecordSettled`], [`Method::RecordFired`] or [`Method::RecordMessage`].
    pub(crate) method: Method,
    /// Its run.
    pub(crate) run: RunId,
    /// For a step, the number of the occurrence that it took.
    pub(crate) taken: Option<NonZeroU64>,
    /// For a step, the commands that its writes carry out, in their order: a `run` for each attempt and a `set_timer` for each timer; and none for an attempt that it settles in place of opening it.
    pub(crate) commands: Vec<Command>,
    /// For a step, whether its record's write ends the run.
    pub(crate) ends: bool,
    /// Where the counter that the test gave stood as the write was kept, 0 where it gave none.
    pub(crate) polled: u64,
}

impl Written {
    /// Returns a write that the tables kept of `run` by `method`, which is not a step.
    pub(crate) fn not_a_step(method: Method, run: &RunId) -> Self {
        Self {
            method,
            run: run.clone(),
            taken: None,
            commands: Vec::new(),
            ends: false,
            polled: 0,
        }
    }

    /// Returns the commands that `step`'s writes carry out, in their order.
    pub(crate) fn commands(step: &StepWrite) -> Vec<Command> {
        (step.writes().iter())
            .filter_map(|write| match write {
                Write::Attempt(attempt) => Some(Command::Run((**attempt).clone())),
                Write::NoRunner(_) => None,
                Write::Timer { key, at } => Some(Command::SetTimer {
                    key: key.clone(),
                    at: *at,
                }),
            })
            .collect()
    }
}
