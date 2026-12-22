// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal gives (scenario §6): how it stopped, the run's record as it then stands, and each difference between what happened and what the scenario expected.
//!
//! Of the four ways in which a rehearsal stops, this build writes three: `waiting` comes with the first node that leaves a run live with nothing due, since every timer and every attempt that this build carries out is due at an instant. `arrivals`, what each arrival's call would have been answered, comes with the first arrival that the machine takes. Of the expectations, a difference of `status` and of an entry of `tokens` is written; one of an entry of `receipts` comes with the first message edge. The types are written, never read here.

use graphs::Name;
use pointer::Pointer;
use runs::record::Record;
use runs::{StartRefusal, Status};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

use crate::ScenarioName;

/// What a rehearsal gives (scenario §6): the scenario's name, how the rehearsal stopped, written under the member `stopped`, with what that way holds, and the differences that it found.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "stopped", rename_all = "snake_case")]
pub enum Rehearsed {
    /// The run ended. The expectations were read against its record.
    Ended {
        /// The scenario's name.
        scenario: ScenarioName,
        /// The run's record as it stands when the rehearsal stops (record §2), with the held clock's instants. It is not kept as a run's record is (record §5), so it has no `expires_at`.
        record: Record,
        /// Each way in which what happened is not what was expected, in the order of the expectations. A scenario passes where there is none.
        differences: Vec<Difference>,
    },
    /// The machine asked for the work of a node that has neither a stand-in nor an example. The rehearsal compared nothing.
    Unanswered {
        /// The scenario's name.
        scenario: ScenarioName,
        /// The node whose work was asked for.
        node: Name,
        /// The run's record as it stands when the rehearsal stops (record §2), with the held clock's instants. It is not kept as a run's record is (record §5), so it has no `expires_at`.
        record: Record,
        /// None, since the rehearsal compared nothing.
        differences: [Difference; 0],
    },
    /// The start was refused (starts §2), so there is no run and no record. The rehearsal compared nothing.
    Refused {
        /// The scenario's name.
        scenario: ScenarioName,
        /// The step at which the start was refused, and its violation, as a start's refusal says both (starts §2).
        refusal: StartRefusal,
        /// None, since the rehearsal compared nothing.
        differences: [Difference; 0],
    },
}

/// A way in which what happened is not what was expected (scenario §6).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Difference {
    /// A JSON Pointer (RFC 6901) to the expectation in the scenario: `/expect/status`, or an entry of `/expect/tokens`.
    pub at: Pointer,
    /// What the scenario holds there.
    pub expected: Value,
    /// What happened instead, where something did. It is left out where an entry of `tokens` found no token of its node, on its port where it names one, after the point from which it was tried.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub found: Option<Happened>,
}

/// What happened in the stead of an expectation (scenario §6): the run's status, or a token that did not fit.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Happened {
    /// For `status`: the run's status.
    Status(Status),
    /// For an entry of `tokens`: the first token of the entry's node, on the entry's port where it names one, after the point from which the entry was tried.
    Token {
        /// The token's port.
        port: Name,
        /// What its payload holds at each of the entry's pointers. A pointer that leads nowhere in the payload is left out.
        holds: BTreeMap<Pointer, Value>,
    },
}
