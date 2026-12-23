// SPDX-License-Identifier: Apache-2.0
//! A run's record (record §1, §2), as runs' formats state it ([`Record`]), worked out after each step from the record before it, the step, and what the runner saw, and after an attempt is handed out from the record before it: the one reading of a run's state that a reader is shown. A runner writes it after each step (machine §3), and the local runner also as it hands an attempt out, which no step does ([`record_handed_out`]); it is no command, and nothing that decides what a run does reads it.
//!
//! The parts are the run's own fields, each firing and each token (record §7). Each is worked out in [`run`], [`firings`] and [`tokens`], and a part says, as `changed`, the number of the write that last changed it: [`record_after`] keeps a part that is the same as it stood before with the number that it had, and gives every other the record's next number. A step that changes no part gives the record before as it stood, with its number.
//!
//! What a step's state no longer holds, the record keeps from the record before: the instants at which a firing started and settled, the configuration of a firing whose job has closed, each attempt and how it ended, and the instant at which each token was taken. What the state never held comes with the step: the instant from its `now`, a run's output or error from its `finish`, an attempt's failure from the settlement that the step took, judged as the step judged it, the instant from which an attempt could be handed out from its `run`, and a job's kind from the graph. What only the runner saw, the workflow's name, the start's key and who started the run, is [`Seen`]; which worker took an attempt, and when, is the hand-out's, and a step keeps it from the record before. Whether a job is handed out is read from its newest attempt: it is where that attempt was handed out and has not ended.
//!
//! Nothing in the machine reads a record: [`apply`](crate::apply) and what it calls take a state and an occurrence, and the record is worked out from what a step gave, after it. So a record may be behind its run, and is never ahead of it (record §1).

mod firings;
mod hand_out;
mod run;
mod tokens;

use std::num::NonZeroU64;

use check::Graph;
use graphs::WorkflowName;
use runs::record::{self, Record};
use runs::{Instant, Occurrence, StartKey};

use crate::Step;

pub use hand_out::record_handed_out;

/// What the runner saw beside a run's state, which a record holds (record §1): no step works any of it out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The workflow's name.
    pub workflow: WorkflowName,
    /// The start's key, where it had one (starts §3).
    pub key: Option<StartKey>,
    /// The name of the principal that started the run, for a start by name: a principal's name, which is access's word, as its text.
    pub started_by: Option<String>,
}

/// Returns the record after `step`, which `occurrence`, recorded at `now`, made of the run whose record was `before`, or of a run that had none where `before` is none; `graph` is the checked graph of the run's revision, which the step was applied with, and `seen` what the runner saw (record §1).
///
/// A record with none before has the number 1, and each of its parts is changed at 1. Otherwise a part that is the same as it stood before keeps the number that it had, and every other part is changed at the next number, which the record then has; where no part changed, the record is `before` as it stood. So a step that changes nothing, as a duplicate does (law 4), writes no new number.
///
/// The function reads nothing but its arguments: the same arguments give the same record.
#[must_use]
pub fn record_after(
    before: Option<&Record>,
    graph: &Graph,
    occurrence: &Occurrence,
    now: Instant,
    step: &Step,
    seen: &Seen,
) -> Record {
    let next = before.map_or(NonZeroU64::MIN, |before| before.number.saturating_add(1));
    let firings = firings::written(
        before.map_or(&[][..], |before| &before.firings),
        graph,
        occurrence,
        step,
        now,
        next,
    );
    let run = run::written(
        before.map(|before| &before.run),
        graph,
        &firings,
        step,
        now,
        seen,
        next,
    );
    let tokens = tokens::written(
        before.map_or(&[][..], |before| &before.tokens),
        &step.state.tokens,
        now,
        next,
    );
    let changed = run.changed == next
        || firings.iter().any(|firing| firing.changed == next)
        || tokens.iter().any(|token| token.changed == next);
    let number = match before {
        Some(before) if !changed => before.number,
        Some(_) | None => next,
    };
    Record {
        number,
        run,
        firings,
        tokens,
    }
}

/// A part of a record (record §7), which says the number of the write that last changed it.
trait Part: PartialEq + Sized {
    /// Returns the number of the write that last changed the part.
    fn changed(&self) -> NonZeroU64;

    /// Returns the part, saying that the write numbered `changed` last changed it.
    fn changed_at(self, changed: NonZeroU64) -> Self;
}

impl Part for record::Run {
    fn changed(&self) -> NonZeroU64 {
        self.changed
    }

    fn changed_at(self, changed: NonZeroU64) -> Self {
        Self { changed, ..self }
    }
}

impl Part for record::Firing {
    fn changed(&self) -> NonZeroU64 {
        self.changed
    }

    fn changed_at(self, changed: NonZeroU64) -> Self {
        Self { changed, ..self }
    }
}

/// Returns `part`, worked out at the write numbered `next`, as the record holds it: with the number that it had where it is the same as it stood before, as `before`, and else changed at `next`.
fn stamped<P: Part>(part: P, before: Option<&P>, next: NonZeroU64) -> P {
    let Some(before) = before else {
        return part.changed_at(next);
    };
    let kept = part.changed_at(before.changed());
    if kept == *before {
        kept
    } else {
        kept.changed_at(next)
    }
}
