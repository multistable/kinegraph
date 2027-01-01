// SPDX-License-Identifier: Apache-2.0
//! `message`: whoever may sends a run a message for one of its receives, and is answered what the machine made of it, a [`MessageReply`](crate::MessageReply) (API §7.1, foundations §2.5).
//!
//! The body is read as a server reads it, as `start`'s is, from an object alone: a member that the call does not take is refused, and so is one in another form, null among them but for the payload, which is any JSON value. A message for a process, which names its firing and the message in place of a receive (API §7.1), is taken by nothing that a server of this build runs, so its `node`, `tag` and `name` are members that the call does not take. Who sent the message is no member: it is the principal that asks. That a payload is within a value's bound (bounds §1) is the call's to judge, before it reads the body by this type: this reader takes one that is past it, as `deploy`'s takes its evidence.

use graphs::Name;
use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::{ArrivalId, RunId};

/// The body of `message`: a message for a receive of the run.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct MessageBody {
    /// The id of the run that the message is for.
    pub run: RunId,
    /// The message's id, which its sender gives: a text of 1 to 128 characters (API §7.1). A message sent again with the same id is given the first verdict that applies then: `duplicate` where the first was taken and the run has not ended and was not asked to stop, and `run_ended` where it has ended or was asked to stop since (API §8).
    #[schemars(extend("minLength" = 1, "maxLength" = MessageBody::MOST_ID_CHARACTERS))]
    pub id: ArrivalId,
    /// The name of the receive that the message is for.
    pub receive: Name,
    /// What the message carries: any JSON value, null among them, held to a value's bound (bounds §1).
    pub payload: Value,
}

impl MessageBody {
    /// The most characters, each a Unicode code point, that a message's id may hold: it is "a text of 1 to 128 characters" (API §7.1). The id stands in the names of what the run keeps of the message, and the index of a store holds no name of every length.
    pub const MOST_ID_CHARACTERS: usize = 128;
}

/// The body of `message` as it is read, before a [`MessageBody`] is made of its members.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Unchecked {
    /// The run's id.
    run: RunId,
    /// The message's id.
    #[serde(deserialize_with = "id")]
    id: ArrivalId,
    /// The receive's name.
    #[serde(deserialize_with = "receive")]
    receive: Name,
    /// The payload.
    payload: Value,
}

impl<'de> Deserialize<'de> for MessageBody {
    /// Reads a body from an object alone, with each member that the call takes in the form that its page gives and no other member.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Unchecked {
            run,
            id,
            receive,
            payload,
        } = super::object(deserializer)?;
        Ok(Self {
            run,
            id,
            receive,
            payload,
        })
    }
}

/// Reads a message's id, and refuses an empty text and one of more than [`MessageBody::MOST_ID_CHARACTERS`] characters, neither of which is one (API §7.1).
fn id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ArrivalId, D::Error> {
    let text = String::deserialize(deserializer)?;
    if text.is_empty() || text.chars().count() > MessageBody::MOST_ID_CHARACTERS {
        return Err(D::Error::custom("not a message's id"));
    }
    Ok(ArrivalId(text))
}

/// Reads a receive's name, and refuses a text that is not written as one is (kinds §5).
fn receive<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Name, D::Error> {
    let text = String::deserialize(deserializer)?;
    Name::written(&text).ok_or_else(|| D::Error::custom("not a receive's name"))
}
