// SPDX-License-Identifier: Apache-2.0
//! A start's refusal (starts §2): the step of the start's judging that refused it, and the violation where there is one.
//!
//! It is what the problem `start_refused` states as its details, `step` and `violation` (API §4), and it is written as those details are. It is written and never read here.
//!
//! Of the four steps that can refuse a start, `key` comes with the first trigger that works a key out (starts §4.1); the judging of this build gives the other three.
//!
//! The example stands here and not on the type, whose own text is the description that its schema carries.
//!
//! # Examples
//!
//! ```
//! use kinegraph_runs::{StartRefusal, StartStep};
//!
//! let refusal = StartRefusal {
//!     step: StartStep::Workflow,
//!     violation: None,
//! };
//! assert_eq!(
//!     serde_json::to_value(&refusal)?,
//!     serde_json::json!({"step": "workflow"})
//! );
//! # Ok::<(), serde_json::Error>(())
//! ```

use schemars::JsonSchema;
use serde::Serialize;

use crate::Violation;

/// Why a start was refused: the step that refused it, by the name that starts §2 gives the step, and the violation where there is one (types §2.5). A start that is refused makes no run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StartRefusal {
    /// The step that refused the start.
    pub step: StartStep,
    /// The violation of the value that the step judged, where it does not pass its schema or a value's bound (types §2.5, bounds §1). It is left out where there is none, as where no workflow of the name is live.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub violation: Option<Violation>,
}

/// A step of a start's judging that can refuse it, by the name that starts §2 gives it, in the page's order. The first step, a key that the start carries already, answers with a run and refuses nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StartStep {
    /// No workflow of the name is live in the space, the workflow has no trigger that takes a start this way, the start names a trigger that is not one of them, or more than one of them takes it and the start names none (starts §1).
    Workflow,
    /// The event does not pass the trigger's `event_schema`, or a value's bound (bounds §1).
    Event,
    /// The trigger's `input_mapping` cannot be worked out, or the input does not pass the workflow's `input_schema` or a value's bound (bounds §1).
    Input,
}
