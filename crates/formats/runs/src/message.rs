// SPDX-License-Identifier: Apache-2.0
//! What a message says beside its payload, and what the machine made of one (foundations §2.5, record §2.5): what the message is for, who sent it, the verdict by its name, what whoever sent it is answered, and what became of one that a message edge was to send, its receipt by its name.
//!
//! What a message is for and who sent it are each a sum that grows by adding: this build writes a receive of the run, by its name, and a principal, by its name. A process's firing with the message's name, and a run with the message edge that sent the message, each come with what takes such a message or sends one. Each is written as an object, whose members say which case it is, and a published schema of one takes a case that it does not state, which a reader takes as one of a later build (versions §2).

use graphs::Name;
use own_members::own_members_only;
use schemars::{JsonSchema, Schema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Violation;

/// What a message is for (record §2.5): a receive of the run, by its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(transform = for_what_a_later_build_names)]
pub enum MessageFor {
    /// A receive of the run, by its name.
    #[schemars(title = "MessageForReceive")]
    Receive(Name),
}

/// Who sent a message (record §2.5): a principal, by its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(transform = sent_by_whom_a_later_build_names)]
pub enum Sender {
    /// A principal, by its name (principals §2), which is access's word, written as its text.
    #[schemars(title = "SenderPrincipal")]
    Principal(String),
}

/// Adds to the schema of [`MessageFor`] the case of what a later build names.
fn for_what_a_later_build_names(schema: &mut Schema) {
    add_later_case(
        schema,
        "MessageForLater",
        "Of a case that a later build adds: what a message is for, where that is no receive of the run (record §2.5).",
    );
}

/// Adds to the schema of [`Sender`] the case of whom a later build names.
fn sent_by_whom_a_later_build_names(schema: &mut Schema) {
    add_later_case(
        schema,
        "SenderLater",
        "Of a case that a later build adds: who sent a message, where that is no principal (record §2.5).",
    );
}

/// Adds to `schema`, a sum whose every case is an object of one required member that is the case's own, the later case, titled `title` and described by `said`: an object that has none of those members. So the cases stay told apart by the member that each has, a case of this build that is not in form is refused, and the later case states no member as refused, since a reader reads past what it does not know (API §9).
fn add_later_case(schema: &mut Schema, title: &str, said: &str) {
    let Some(Value::Array(cases)) = schema.get_mut("oneOf") else {
        return;
    };
    let own: Vec<Value> = (cases.iter())
        .filter_map(|case| case.get("required"))
        .map(|required| json!({"required": required}))
        .collect();
    cases.push(json!({
        "type": "object",
        "title": title,
        "description": said,
        "not": {"anyOf": own},
    }));
}

/// The verdict of a message, by the name that foundations §2.5 gives it: the first of the seven that applies, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MessageVerdict {
    /// The run has ended, or was asked to stop.
    RunEnded,
    /// The run has no such receive.
    NoReceive,
    /// The payload does not pass the receive's schema.
    Violated,
    /// An arrival with the message's id was taken before.
    Duplicate,
    /// The receive takes one message, and has taken it.
    Taken,
    /// The receive is at its cap.
    Full,
    /// The receive admitted the message.
    Admitted,
}

/// A receipt: what became of a message that a message edge was to send, by the name that foundations §2.5 gives it, `sent`, or why it was not sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Receipt {
    /// The message was sent.
    Sent,
    /// The edge's guard was false.
    GuardFalse,
    /// The edge's guard could not be evaluated.
    GuardFailed,
    /// The message's payload could not be worked out.
    PayloadFailed,
    /// The called run was no longer live.
    NotLive,
    /// The sending failed.
    SendFailed,
}

impl Receipt {
    /// Returns the receipt's name, as foundations §2.5 and a file write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Sent => "sent",
            Self::GuardFalse => "guard_false",
            Self::GuardFailed => "guard_failed",
            Self::PayloadFailed => "payload_failed",
            Self::NotLive => "not_live",
            Self::SendFailed => "send_failed",
        }
    }
}

/// What the machine made of a message, which is what whoever sent it is answered (machine §1, API §7.1): its verdict, and the violation beside `violated` alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "verdict", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum MessageReply {
    /// The run has ended, or was asked to stop.
    #[schemars(title = "MessageReplyRunEnded")]
    RunEnded,
    /// The run has no such receive.
    #[schemars(title = "MessageReplyNoReceive")]
    NoReceive,
    /// The payload does not pass the receive's schema.
    #[schemars(title = "MessageReplyViolated")]
    Violated {
        /// Where the payload does not pass, and what was expected there (types §2.5).
        violation: Violation,
    },
    /// An arrival with the message's id was taken before.
    #[schemars(title = "MessageReplyDuplicate")]
    Duplicate,
    /// The receive takes one message, and has taken it.
    #[schemars(title = "MessageReplyTaken")]
    Taken,
    /// The receive is at its cap.
    #[schemars(title = "MessageReplyFull")]
    Full,
    /// The receive admitted the message.
    #[schemars(title = "MessageReplyAdmitted")]
    Admitted,
}

impl MessageReply {
    /// Returns the verdict alone, by which a state and a record hold it.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::{MessageReply, MessageVerdict};
    ///
    /// assert_eq!(MessageReply::Full.verdict(), MessageVerdict::Full);
    /// ```
    #[must_use]
    pub const fn verdict(&self) -> MessageVerdict {
        match self {
            Self::RunEnded => MessageVerdict::RunEnded,
            Self::NoReceive => MessageVerdict::NoReceive,
            Self::Violated { violation: _ } => MessageVerdict::Violated,
            Self::Duplicate => MessageVerdict::Duplicate,
            Self::Taken => MessageVerdict::Taken,
            Self::Full => MessageVerdict::Full,
            Self::Admitted => MessageVerdict::Admitted,
        }
    }
}
