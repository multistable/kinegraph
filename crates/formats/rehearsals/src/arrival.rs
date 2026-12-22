// SPDX-License-Identifier: Apache-2.0
//! An arrival: what a scenario has reach the run from outside, at a stated time (scenario §3, §8).
//!
//! Each of its three cases is named after a call of the API, and holds what that call takes (API §7.1), without `run`, and nothing of an approval that a process asked for: no `id` that names one, and neither a question's two answers nor its `value`, since a rehearsal takes no turn (§4). An arrival is held to nothing but its form: the run judges it as it judges any (§3, §6).

use graphs::Name;
use runs::Tag;
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

/// Something that reaches the run at its start and `after_seconds` (scenario §3): a message, a person's answer, or a request to stop, by exactly one of three fields.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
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
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields)]
pub enum Message {
    /// To a receive.
    ToReceive {
        /// The receive's name.
        receive: Name,
        /// What the message carries.
        payload: Value,
        /// The message's id. It is the arrival's number in the list, from 1 and as text, where left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schemars(length(min = 1))]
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
        /// What the message carries.
        payload: Value,
        /// The message's id. It is the arrival's number in the list, from 1 and as text, where left out.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[schemars(length(min = 1))]
        id: Option<String>,
    },
}

/// A person's answer that a scenario gives (scenario §3, API §7.1): to an approval node's approval or to a held firing, by the firing.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct ArrivedAnswer {
    /// The firing's node.
    pub node: Name,
    /// The firing's tag, written as a record writes one (record §2.2). It is the root tag where left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<Tag>,
    /// The answer.
    pub answer: AnswerWord,
    /// What the person said beside an approval's answer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// An answer that a scenario may give, by the word that the call `answer` takes (API §7.1): an approval's two, and a held firing's two. A question's two are a process's, which a rehearsal does not ask (scenario §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnswerWord {
    /// The approval is given.
    Approve,
    /// The approval is refused.
    Reject,
    /// The held firing is run again.
    Again,
    /// The held firing fails.
    Fail,
}

/// A request to stop, which holds nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Stop {}
