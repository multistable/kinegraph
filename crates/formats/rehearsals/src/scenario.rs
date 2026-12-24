// SPDX-License-Identifier: Apache-2.0
//! A scenario: the file with which a workflow is rehearsed (scenario §1), with what it answers for a node's work (§2) and what it expects (§5). What reaches the run from outside while it runs is [`Arrival`](crate::Arrival) (§3).
//!
//! Every object is exact: it takes the fields that the page names and no other, as the page says of every field of a scenario (§1). A payload, an event and what an expectation holds at a pointer are values, as a token's payload is.
//!
//! The types are read as well as written. Alone they hold a value to less than the scenario's schema does, so the reader of a scenario holds its value to the schema first and reads it by them only once it has passed. An event and an emission's payload that are written `null` hold the null: only one that is left out is none (types §2.6).

use std::collections::BTreeMap;

use access::Space;
use graphs::{Name, One};
use pointer::Pointer;
use runs::{Failure, GivenInstant, Status};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::Arrival;

/// A scenario (scenario §1): the document that it rehearses, how the run starts, what is answered for each node's work, what reaches the run while it runs, and what must have happened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Scenario {
    /// The version of this format, which is `1`.
    #[serde(deserialize_with = "one")]
    pub scenario: One,
    /// The scenario's name, by which a result names it.
    pub name: ScenarioName,
    /// What the scenario shows, for whoever reads it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The path of the document that is rehearsed, from the scenario's own folder. It is checked beside its project's lock file (manifest §5).
    pub document: String,
    /// The name that the source `space` reads (document §4). It is `rehearsal` where left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<Space>,
    /// The instant at which the run starts, as one that the engine did not write may be written, and written as the engine writes it (types §2.6). It is `2000-01-01T00:00:00Z` where left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<GivenInstant>,
    /// The id of the trigger that the run starts from. A document with one trigger needs none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trigger: Option<Name>,
    /// The trigger's event. It is an empty object where left out.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "given"
    )]
    pub event: Option<Value>,
    /// What is answered for a node's work, by the node's id (§2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stand_ins: Option<BTreeMap<Name, StandIn>>,
    /// What reaches the run from outside while it runs, in the order in which a rehearsal owes it (§3, §4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arrivals: Option<Vec<Arrival>>,
    /// What must have happened (§5). A scenario with none has no difference to find.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expect: Option<Expect>,
}

/// A scenario's name, by which a result names it (scenario §1). It is any text, compared as it is written.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct ScenarioName(pub String);

/// What a scenario answers for one node's work (scenario §2). Each firing of the node is answered from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields)]
pub enum StandIn {
    /// An effect's, or a placeholder's: one answer, which every attempt takes.
    Answer(Answer),
    /// An effect's, or a placeholder's: an answer for each attempt. Attempt 1 takes the list's first answer, attempt 2 its second, and an attempt past the list's end takes its last.
    Attempts {
        /// The answers, at least one.
        #[schemars(length(min = 1))]
        attempts: Vec<Answer>,
    },
    /// A process's or a call's: what the firing emits, and when. A stand-in with no emission on a port that closes leaves its firing open.
    Emits {
        /// The emissions, in the order in which a rehearsal owes them for one command (§4).
        emits: Vec<Emission>,
    },
}

/// How one attempt at an effect's work ends (scenario §2): with exactly one of the two fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields)]
pub enum Answer {
    /// The attempt gives a payload for `main`, which must pass the port's schema.
    Output {
        /// The payload that the attempt gives for `main`.
        output: Value,
    },
    /// The attempt fails.
    Error {
        /// The failure that the attempt ends in, written as a worker writes one (worker §3). Its error type must be one that an attempt of its node can fail with, with details that pass (errors §5). Where its type is one with which the engine or a runner fails an attempt, it must also say of another attempt what the type's row says (errors §3.1): `retryable` as the row has it and no `retry_after_seconds`, except for `failure.violated`, whose row leaves both to the failure (scenario §2).
        error: Failure,
    },
}

/// One emission of a process's or a call's stand-in (scenario §2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Emission {
    /// The port that the firing emits on. For a process, one of the node's ports, `failed` among them, where the payload is an error (errors §1). For a call, `completed`, where the payload is the called run's output; `failed`, where it is the called run's error; or the name of an emit that the call has a port for.
    pub port: Name,
    /// What the firing emits there. It is an empty object where left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default, deserialize_with = "given")]
    pub payload: Option<Value>,
    /// How long after the firing started, in seconds. It is 0 where left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0))]
    pub after_seconds: Option<f64>,
}

/// What must have happened (scenario §5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Expect {
    /// The run's status when the rehearsal stops.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    /// The tokens that the run must have emitted, in this order, with others between them where the run emitted others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<Vec<ExpectedToken>>,
    /// The receipts that the run's message edges must have written, in this order, with others between them where they wrote others.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipts: Option<Vec<ExpectedReceipt>>,
}

/// A token that the run must have emitted (scenario §5). A token fits it where its node is the entry's, its port is the entry's where the entry names one, and its payload holds, at each of the entry's pointers, a value equal to the entry's (types §2.6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct ExpectedToken {
    /// The node that emitted it.
    pub node: Name,
    /// The port that it was emitted on, where the scenario cares for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<Name>,
    /// What its payload must hold, by JSON Pointer (RFC 6901). A pointer that leads nowhere in the payload equals nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holds: Option<BTreeMap<Pointer, Value>>,
}

/// A receipt that a message edge must have written (scenario §5). A receipt fits where both its edge and its name are the entry's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct ExpectedReceipt {
    /// The message edge's id.
    pub edge: Name,
    /// The receipt, by the name that the foundations give it (foundations §2.5). It is a text until runs' formats give a receipt's name a type, and then takes it.
    pub receipt: String,
}

/// Reads the version `1`, and refuses any other: the schema states it as the one constant, so a value that it took holds `1`.
fn one<'de, D: Deserializer<'de>>(deserializer: D) -> Result<One, D::Error> {
    // The schema's `const` takes `1.0` as `1`, as JSON Schema compares numbers by their value.
    let version = Value::deserialize(deserializer)?;
    if version.as_number().and_then(number::whole_number) == Some(number::Whole::Unsigned(1)) {
        Ok(One)
    } else {
        Err(serde::de::Error::custom("not the version 1"))
    }
}

/// Reads a value that is written, a `null` among them, as some value, so that `null` is held as itself; a field that is left out is none, by its `default` (types §2.6).
fn given<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}
