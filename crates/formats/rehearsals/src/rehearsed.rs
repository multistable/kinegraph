// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal gives (scenario §6): how it stopped, the run's record as it then stands, and each difference between what happened and what the scenario expected.
//!
//! Of the four ways in which a rehearsal stops, this build writes three: `waiting` comes with the first node that leaves a run live with nothing due, since every timer and every attempt that this build carries out is due at an instant. `arrivals`, what each arrival's call would have been answered, comes with the first arrival that the machine takes. Of the expectations, a difference of `status` and of an entry of `tokens` is written; one of an entry of `receipts` comes with the first message edge. The types are written, never read here.

use graphs::Name;
use own_members::own_members_only;
use pointer::Pointer;
use runs::record::Record;
use runs::{StartRefusal, Status};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

use crate::{ExpectedToken, ScenarioName};

/// What a rehearsal gives (scenario §6): the scenario's name, how the rehearsal stopped, written under the member `stopped`, with what that way holds, and the differences that it found. The schema of each way refuses a member that only another way holds, so that a `refused` result with a `record` does not pass.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "stopped", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum Rehearsed {
    /// The run ended. The expectations were read against its record.
    Ended {
        /// The scenario's name.
        scenario: ScenarioName,
        /// The run's record as it stands when the rehearsal stops (record §2), with the held clock's instants. No job of it is handed out, since a rehearsal has no worker (scenario §2): an attempt names none and has no `handed_out_at`, and where an attempt at an effect's work has ended, its `ended_at` is its `ready_at`. It is not kept as a run's record is (record §5), so it has no `expires_at`.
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
        /// The run's record as it stands when the rehearsal stops (record §2), with the held clock's instants. No job of it is handed out, since a rehearsal has no worker (scenario §2): an attempt names none and has no `handed_out_at`, and where an attempt at an effect's work has ended, its `ended_at` is its `ready_at`. It is not kept as a run's record is (record §5), so it has no `expires_at`.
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

/// A way in which what happened is not what was expected (scenario §6), by the expectation that it is of: each holds `at`, a JSON Pointer (RFC 6901) to the expectation in the scenario, `expected`, what the scenario holds there, and `found`, of that expectation's own kind, where something was found.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields)]
pub enum Difference {
    /// Of `status`: the run stopped with another status.
    Status {
        /// `/expect/status`.
        at: Pointer,
        /// The status that the scenario expects.
        expected: Status,
        /// The run's status.
        found: Status,
    },
    /// Of an entry of `tokens`: no token after the point from which the entry was tried fits it.
    Token {
        /// The entry, under `/expect/tokens`.
        at: Pointer,
        /// The entry, as the scenario holds it.
        expected: ExpectedToken,
        /// The first token of the entry's node, on the entry's port where it names one, after the point from which the entry was tried. It is left out where there was none.
        #[serde(skip_serializing_if = "Option::is_none")]
        found: Option<FoundToken>,
    },
}

/// A token found in the stead of an entry of `tokens` (scenario §6): its port, and what its payload holds at each of the entry's pointers.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct FoundToken {
    /// The token's port.
    pub port: Name,
    /// What its payload holds at each of the entry's pointers. A pointer that leads nowhere in the payload is left out.
    pub holds: BTreeMap<Pointer, Value>,
}
