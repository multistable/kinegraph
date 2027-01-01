// SPDX-License-Identifier: Apache-2.0
//! The steps that a rehearsal made: each occurrence that it gave the machine, in the order given, with the instant at which it gave it and the commands that the step asked for (machine §6).

use rehearsals::Rehearsed;
use runs::{Command, Instant, Occurrence};

/// What a rehearsal gives, with the steps that it made on the way: none where its start was refused; through the step that asked `finish`, and then one for each arrival that was due after it, where it ended; every step where it stopped waiting; and through the step that asked for the work that nothing answers where it stopped unanswered.
#[derive(Clone, Debug, PartialEq)]
pub struct Steps {
    /// What the rehearsal gives, as [`super::rehearse`] gives it.
    pub rehearsed: Rehearsed,
    /// Each step that the rehearsal made, in the order made: the start's first.
    pub made: Vec<StepMade>,
}

/// A step as the rehearsal made it: the occurrence that it gave the machine, the instant at which it gave it, and the commands that the step asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct StepMade {
    /// The occurrence that the rehearsal gave the machine.
    pub occurrence: Occurrence,
    /// The instant at which it gave it, the step's `now`.
    pub at: Instant,
    /// The commands that the step asked for, in their order (machine §6).
    pub commands: Vec<Command>,
}
