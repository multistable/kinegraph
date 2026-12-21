// SPDX-License-Identifier: Apache-2.0
//! What happened to a run, as the machine takes it in (machine §2): of the ten kinds of occurrence, the three that are here so far: its start, an attempt that settled, and a timer whose time came. Each other comes with the step that takes it, and a start's caller comes with calls.
//!
//! An occurrence is written as an object whose member `occurrence` names its kind, beside what names it and what it carries. Its id is made from these (machine §2): the run's id for a start, and the occurrence's kind and the key that it names for the other two. The runner keeps it with the instant at which it recorded it, so that applying the occurrences again gives the same state (machine §1).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use access::Space;
use graphs::Name;

use crate::{AttemptKey, RunId, Settlement, TimerKey};

/// One thing that happened to a run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "occurrence", rename_all = "snake_case")]
pub enum Occurrence {
    /// The run started (machine §5.1). It holds no caller yet: a run that a call started, and the caller that the start then carries (machine §2), come with calls.
    Started {
        /// The run's id, which is the occurrence's id.
        run: RunId,
        /// The trigger that the run started from: its node's id.
        trigger: Name,
        /// The event, which the trigger emits on `main`.
        event: Value,
        /// The run's input.
        input: Value,
        /// The run's space.
        space: Space,
    },
    /// An attempt at a firing's work ended (machine §5.3).
    AttemptSettled {
        /// The attempt's key, the key of the `run` that asked for the attempt.
        key: AttemptKey,
        /// How the attempt ended: its result or its failure.
        settlement: Settlement,
    },
    /// A timer's time came (machine §5.5).
    TimerFired {
        /// The timer's key, the key of the `set_timer` that set it.
        key: TimerKey,
    },
}
