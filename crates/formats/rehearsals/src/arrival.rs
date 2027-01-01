// SPDX-License-Identifier: Apache-2.0
//! An arrival: what a scenario has reach the run from outside, at a stated time (scenario §3, §8).
//!
//! Each of its three cases is named after a call of the API, and holds what that call takes (API §7.1), without `run`, and nothing of an approval that a process asked for: no `id` that names one, and neither a question's two answers nor its `value`, since a rehearsal takes no turn (§4). An arrival is held to its form, and a message's payload to a value's bound (bounds §1), and neither to anything else: the run judges it as it judges any (§3, §6). The schema cannot state the bound, so the reader of a scenario judges it.

use graphs::Name;
use runs::{MessageBody, Tag};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Something that reaches the run at its start and `after_seconds` (scenario §3): a message, a person's answer, or a request to stop, by exactly one of three fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields)]
pub enum Arrival {
    /// A message, for a receive or for a process; the rehearsal gives the machine a `message`.
    Message {
        /// How long after the run's start, in seconds. It is 0 where left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schemars(range(min = 0))]
        after_seconds: Option<f64>,
        /// The message, as the call `message` takes it.
        message: Message,
    },
    /// A person's answer, to an approval or to a held firing; the rehearsal gives the machine an `answered` or a `hold_answered`.
    Answer {
        /// How long after the run's start, in seconds. It is 0 where left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schemars(range(min = 0))]
        after_seconds: Option<f64>,
        /// The answer, as the call `answer` takes it.
        answer: ArrivedAnswer,
    },
    /// A request to stop the run; the rehearsal gives the machine a `stop_requested`.
    Stop {
        /// How long after the run's start, in seconds. It is 0 where left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schemars(range(min = 0))]
        after_seconds: Option<f64>,
        /// An empty object, since the call `stop` takes nothing but the run.
        stop: Stop,
    },
}

/// A message that a scenario sends (scenario §3, API §7.1): to a receive by its name, or to a process's firing by its node, its tag and the message's name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields)]
pub enum Message {
    /// To a receive.
    ToReceive {
        /// The receive's name.
        receive: Name,
        /// What the message carries, within a value's bound (bounds §1).
        payload: Value,
        /// The message's id, of 1 to 128 characters. It is the arrival's number in the list, from 1 and as text, where left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schemars(extend("minLength" = 1, "maxLength" = MessageBody::MOST_ID_CHARACTERS))]
        id: Option<String>,
    },
    /// To a process's firing.
    ToProcess {
        /// The process's node.
        node: Name,
        /// The firing's tag, written as a record writes one (record §2.2). It is the root tag where left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        tag: Option<Tag>,
        /// The message's name.
        name: Name,
        /// What the message carries, within a value's bound (bounds §1).
        payload: Value,
        /// The message's id, of 1 to 128 characters. It is the arrival's number in the list, from 1 and as text, where left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schemars(extend("minLength" = 1, "maxLength" = MessageBody::MOST_ID_CHARACTERS))]
        id: Option<String>,
    },
}

/// A person's answer that a scenario gives (scenario §3, API §7.1), by the firing: to an approval node's approval, or to a held firing. Each holds its own answers, and only an approval's takes a comment, so an answer of one with a word of the other does not pass.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields)]
pub enum ArrivedAnswer {
    /// To an approval node's approval: the rehearsal gives the machine an `answered`.
    ToApproval {
        /// The firing's node.
        node: Name,
        /// The firing's tag, written as a record writes one (record §2.2). It is the root tag where left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        tag: Option<Tag>,
        /// The answer.
        answer: ApprovalAnswer,
        /// What the person said beside the answer.
        #[serde(skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
    },
    /// To a held firing: the rehearsal gives the machine a `hold_answered`.
    ToHeldFiring {
        /// The firing's node.
        node: Name,
        /// The firing's tag, written as a record writes one (record §2.2). It is the root tag where left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        tag: Option<Tag>,
        /// The answer.
        answer: HoldAnswer,
    },
}

/// An approval's answer, by the word that the call `answer` takes for an approval that is no question (API §7.1). A question's two are a process's, which a rehearsal does not ask (scenario §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalAnswer {
    /// The approval is given.
    Approve,
    /// The approval is refused.
    Reject,
}

/// A held firing's answer, by the word that the call `answer` takes for one (API §7.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HoldAnswer {
    /// The held firing is run again.
    Again,
    /// The held firing fails.
    Fail,
}

/// A request to stop, which holds nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Stop {}
