// SPDX-License-Identifier: Apache-2.0
//! A run's status, as its state holds it (machine §7): running, or one of the three final ones that the machine works out (foundations §2.3).
//!
//! A status is written as the page writes it, such as `completed`, and read back as written; a status that the build does not know is refused. A run that has not started has no state (machine §1), so `pending` is the record's alone, as are the endings that are written from outside the machine, `terminated`, `timed_out` and a runner's `failed` (record §2.1, §3).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Where a run that has started stands: `running`, or one of the three final statuses that the machine works out (foundations §2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// The run has started, and has not ended.
    Running,
    /// The run ended quiet, with nothing that failed it, and with its output worked out.
    Completed,
    /// The run ended quiet, and stalled, or with a failure that nothing answered for, or with an output that could not be worked out.
    Failed,
    /// The run was asked to stop, and stopped.
    Cancelled,
}
