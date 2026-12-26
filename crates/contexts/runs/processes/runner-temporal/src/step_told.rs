// SPDX-License-Identifier: Apache-2.0
//! What a run's program tells a watcher of each step that it makes: the commands that it issued for the step, in the order issued, which the runners' suite holds a runner to (foundations §3, L13).

use std::num::NonZeroU64;

use access::Space;
use runs::{Command, RunId};

/// One step of a run's program, as it told its watcher once it issued the step's commands, which may be told of a task that then fails, so that Temporal never got its commands. Where Temporal carries the program on from its history, it makes its steps again and tells each again, under the same number.
#[derive(Clone, Debug, PartialEq)]
pub struct StepTold {
    /// The run's space.
    pub space: Space,
    /// The run's id.
    pub run: RunId,
    /// The step's number in the run, counted from 1.
    pub step: NonZeroU64,
    /// The step's commands, in the order in which the program issued them.
    pub commands: Vec<Command>,
}
