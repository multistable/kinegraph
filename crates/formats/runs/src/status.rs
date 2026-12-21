// SPDX-License-Identifier: Apache-2.0
//! A run's status, as the machine works it out (foundations §2.3): pending, running, or one of three final ones.
//!
//! A status is written as the page writes it, such as `completed`, and read back as written; a status that the build does not know is refused. The endings that are written from outside the machine, `terminated`, `timed_out` and a runner's `failed`, are the record's (record §2.1), and come with it.

use serde::{Deserialize, Serialize};

/// Where a run stands, of the five statuses that the machine works out (foundations §2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// The run has not started.
    Pending,
    /// The run has started, and has not ended.
    Running,
    /// The run ended quiet, with nothing that failed it, and with its output worked out.
    Completed,
    /// The run ended quiet, and stalled, or with a failure that nothing answered for, or with an output that could not be worked out.
    Failed,
    /// The run was asked to stop, and stopped.
    Cancelled,
}
