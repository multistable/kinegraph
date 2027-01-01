// SPDX-License-Identifier: Apache-2.0
//! The calls of runs that this build states: the worker's three, `take`, `beat` and `settle`, and three that a client makes, `start`, `read` and `message` (API §7.1). Of each, the body, and what the engine answers; and three members that bodies hold, a request's [`WaitSeconds`], which `take` and `read` take, how many jobs `take` asks for, [`MaxJobs`], and a run's [`Labels`](crate::Labels), which `start` carries, whose type releases' format states.
//!
//! A worker's body names the protocol's version and holds no member that its call does not take. It is read as the call's schema takes it, by its reader alone: from an object alone, each member in the form that the schema states it in, and refused where it holds a member more at any object that the schema closes, a failure's among them. Each reply may hold members that a worker does not know, and the worker reads past them (API §9); so each reply is read as a worker of this build reads what a later server writes: past such a member, and with a word that it does not know as that word (versions §2). The replies of `beat` and `settle` are each two types: what the call answers, in the form that a server of `/v1` writes, which holds its words alone, and the type that a worker reads it through; `take`'s reply is one type, read as it is written. A client's body is read as a server reads it, from an object alone as a worker's is, and its reply is written. The calls are written so over HTTP; the Temporal runner hands the same attempt over and takes the same result or failure back by its own means (worker §5).

mod beat;
mod job;
mod max_jobs;
mod message;
mod read;
mod settle;
mod start;
mod take;
mod wait;
mod word;

use std::fmt;
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{DeserializeOwned, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

pub use beat::{Beat, BeatReply, BeatReplyRead, BeatVerdict};
pub use job::{Job, SecretRead, Work, named, trace_of};
pub use max_jobs::MaxJobs;
pub use message::MessageBody;
pub(crate) use read::one_object;
pub use read::{NotYetWritten, Read, ReadReply, Unwritten};
pub use settle::{Settle, SettleReply, SettleReplyRead, Settlement};
pub use start::{Start, StartReply, StartVerdict};
pub use take::{Take, TakeReply};
pub use wait::WaitSeconds;
pub use word::Word;

/// Reads a whole number of a client's body that is there as its value, as [`present`](crate::present) does, and as the whole number where it is written with a zero fraction (types §2.6).
fn present_whole<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    number::read_whole(deserializer).map(Some)
}

/// Reads a `T` of a call's body or of a worker's reply, or a violation that a reply holds, from a JSON object alone: a reader that serde derives takes the list of an object's members in their order too, which its schema does not take. A key that the object names twice is refused as `T`'s own reader refuses it.
pub(crate) fn object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    deserializer.deserialize_map(Object(PhantomData))
}

/// Reads a member of a worker's body that is there as its value, as [`present`](crate::present) does, from a JSON object alone, as [`object`] does.
fn present_object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    object(deserializer).map(Some)
}

/// What reads a `T` from a JSON object alone.
struct Object<T>(PhantomData<T>);

impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
    type Value = T;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
        T::deserialize(MapAccessDeserializer::new(map))
    }
}
