// SPDX-License-Identifier: Apache-2.0
//! `start`: a caller asks for a run of a workflow by its name, and is answered with the run that the start made, or with the one that its key names (API §7.1, starts §1 to §3).
//!
//! The body is read as a server reads it, from an object alone: a member that the call does not take is refused, and so is one that it takes in another form, null among them, since a member that is left out is left out and never written as null (API §1). A workflow's name, a trigger's id, a key and labels are each read in the form that their pages give, so a body that holds another is refused as the server refuses it (`malformed`, API §4). Whether the start passes the judging of starts §2 is runs' to say, not this reader's.

use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use graphs::{Name, WorkflowName};

use crate::{Labels, RunId, StartKey};

/// The body of `start`: a start by name (starts §1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Start {
    /// The name of the workflow that the start asks for a run of.
    pub workflow: WorkflowName,
    /// The event that the start carries. Left out, it is an empty object (starts §1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<Map<String, Value>>,
    /// The start's key: a text of at least one character (starts §3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<StartKey>,
    /// The labels that the run is to carry (starts §1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Labels>,
    /// The id of the trigger that the start comes by, where more than one of the workflow's triggers takes a start by name (starts §1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trigger: Option<Name>,
}

/// The body of `start` as it is read, before a [`Start`] is made of its members.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Unchecked {
    /// The workflow's name.
    workflow: WorkflowName,
    /// The event.
    #[serde(default, deserialize_with = "crate::present")]
    event: Option<Map<String, Value>>,
    /// The key.
    #[serde(default, deserialize_with = "crate::present")]
    key: Option<StartKey>,
    /// The labels.
    #[serde(default, deserialize_with = "crate::present")]
    labels: Option<Labels>,
    /// The trigger's id.
    #[serde(default, deserialize_with = "trigger")]
    trigger: Option<Name>,
}

impl<'de> Deserialize<'de> for Start {
    /// Reads a body from an object alone, with each member that the call takes in the form that its page gives and no other member.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Unchecked {
            workflow,
            event,
            key,
            labels,
            trigger,
        } = super::object(deserializer)?;
        Ok(Self {
            workflow,
            event,
            key,
            labels,
            trigger,
        })
    }
}

/// What `start` answers: whether the start made a run, and the run's id (starts §4.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct StartReply {
    /// Whether the start made a run, or its key names one already.
    pub verdict: StartVerdict,
    /// The id of the run that the start made, or of the one that its key names.
    pub run: RunId,
}

/// Whether a start made a run (starts §3, §4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StartVerdict {
    /// The start made the run, which is written: it runs (starts §2).
    Started,
    /// The start's key names a run of the workflow in the space already, and the start made none (starts §3).
    Duplicate,
}

/// Reads a trigger's id, which is a node's id, and refuses a text that is not written as one is (document §2).
fn trigger<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Name>, D::Error> {
    let text = String::deserialize(deserializer)?;
    Name::written(&text)
        .map(Some)
        .ok_or_else(|| D::Error::custom("not a trigger's id"))
}
