// SPDX-License-Identifier: Apache-2.0
//! A problem as a client reads it: the seven members of a reply that refuses, as the problem's schema states each one (API §4); and a reply to a call, which may be one.
//!
//! A [`ProblemRead`] is a type apart from [`Problem`]. A problem is made from a refusal alone, so that its status, its class and its details are its reason's (API §10, H2); a problem that is read is made from what a server wrote, and may name a reason that this build does not know, which a client takes by its class (API §9). So it holds the reason as its name, and [`ProblemRead::reason`] says which reason of this build it is, if any. It states no schema of its own: the schema is [`Problem`]'s.
//!
//! Each member is held as the schema states it: `type` the address of a reason's name, `status` from [`Reason::LEAST_STATUS`] to [`Reason::MOST_STATUS`], `code` one of the six classes, `reason` a reason's name, and `details` an object. A member that it does not know is read past. A `status` written with a zero fraction, such as `410.0`, is read as the whole number, as the schema takes it (types §2.6). The reader differs from the schema in one way: it takes a form that the schema refuses: a reader that serde derives takes an object written as the list of its members in their order too, so a problem written as the list of its seven members is read; no server writes one. A problem of a reason that this build knows is refused where its class is not that reason's, and one that names a reason of the program's own is refused, since the line that carries a problem holds its reason's code and `answers` (command line §5), and no line could carry either: such a reply is no problem, and is read as a reply with no problem is, by its status, as the paragraph below says. That a reason of this build has its own status, address and details is not held.
//!
//! A [`ReplyRead`] is what a client reads a reply to a call as (command line §5). A reply of status 200 is the call's reply, read by its type. Any other is the server's problem where its body is one, carried whole; where it is not, a status of 429, 502, 503 or 504 is what something in front of the server answers where the server cannot be reached for now, `server_unreachable`, and any other is `reply_unread`, as is a reply of status 200 that its type does not read. Each is read as deep as anything that is read may nest (bounds §1), by `nesting::read_json`. A client waits for a reply [`REPLY_SECONDS`] beyond the time for which its call asks the server to hold it (command line §6), [`seconds_waited`] in all.

use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::{Class, ProgramReason, Reason};

#[cfg(doc)]
use crate::Problem;

/// A problem as a client reads it, from the body of a reply that refuses.
///
/// # Examples
///
/// ```
/// use kinegraph_output::{Class, Problem, ProblemRead, Reason, Refusal};
///
/// let written = serde_json::to_value(Problem::from(Refusal::Unavailable))?;
/// let read: ProblemRead = serde_json::from_value(written)?;
/// assert_eq!(read.class(), Class::Transient);
/// assert_eq!(read.reason(), Some(Reason::Unavailable));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProblemRead {
    /// The address at which the server answers the reason.
    address: String,
    /// The reply's status.
    status: u16,
    /// The reason's sentence.
    title: String,
    /// The reason's class.
    class: Class,
    /// The reason's name.
    reason: String,
    /// What the refusal says beyond its reason.
    details: Map<String, Value>,
    /// What the client does next.
    fix: String,
}

impl ProblemRead {
    /// Returns the address at which the server answers the reason, the problem's `type`.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Returns the status of the reply that carried the problem, as the problem says it.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// Returns the reason's sentence, the problem's `title`.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the reason's class, the problem's `code`, by which a client acts on a reason that it does not know.
    #[must_use]
    pub const fn class(&self) -> Class {
        self.class
    }

    /// Returns the reason's name, as the problem writes it, whether or not this build knows the reason.
    #[must_use]
    pub fn reason_name(&self) -> &str {
        &self.reason
    }

    /// Returns the reason of this build that the problem names, or none where this build does not know it.
    #[must_use]
    pub fn reason(&self) -> Option<Reason> {
        Reason::named(&self.reason)
    }

    /// Returns what the refusal says beyond its reason, an empty object where it says nothing.
    #[must_use]
    pub const fn details(&self) -> &Map<String, Value> {
        &self.details
    }

    /// Returns the sentence that says what the client does next, the problem's `fix`.
    #[must_use]
    pub fn fix(&self) -> &str {
        &self.fix
    }
}

/// A problem as it is written, before its members are held to the schema.
#[derive(Deserialize)]
#[serde(expecting = "struct ProblemRead")]
struct Unchecked {
    /// The address at which the server answers the reason.
    #[serde(rename = "type")]
    address: String,
    /// The reply's status.
    #[serde(deserialize_with = "number::read_whole")]
    status: u16,
    /// The reason's sentence.
    title: String,
    /// The reason's class.
    code: Class,
    /// The reason's name.
    reason: String,
    /// What the refusal says beyond its reason.
    details: Map<String, Value>,
    /// What the client does next.
    fix: String,
}

impl<'de> Deserialize<'de> for ProblemRead {
    /// Reads a problem, and refuses one whose `type`, `status` or `reason` the schema does not take, one of a reason of this build with another class, and one that names a reason of the program's own.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let read = Unchecked::deserialize(deserializer)?;
        let named = read
            .address
            .strip_prefix(Reason::ADDRESS)
            .is_some_and(is_a_reasons_name);
        if !named {
            return Err(D::Error::custom(
                "a problem's `type` is the address of a reason's name",
            ));
        }
        if !(Reason::LEAST_STATUS..=Reason::MOST_STATUS).contains(&read.status) {
            return Err(D::Error::custom(format_args!(
                "a problem's `status` is from {} to {}",
                Reason::LEAST_STATUS,
                Reason::MOST_STATUS
            )));
        }
        if !is_a_reasons_name(&read.reason) {
            return Err(D::Error::custom("a problem's `reason` is a reason's name"));
        }
        if let Some(known) = Reason::named(&read.reason)
            && known.class() != read.code
        {
            return Err(D::Error::custom(
                "a problem of a reason that this build knows has that reason's class",
            ));
        }
        if ProgramReason::named(&read.reason).is_some() {
            return Err(D::Error::custom(
                "a problem's `reason` is never one of the program's own",
            ));
        }
        Ok(Self {
            address: read.address,
            status: read.status,
            title: read.title,
            class: read.code,
            reason: read.reason,
            details: read.details,
            fix: read.fix,
        })
    }
}

/// Returns whether the text is a reason's name, as [`REASON_PATTERN`](crate::problem::REASON_PATTERN) writes one: words of `a` to `z`, each joined to the next by one underscore.
pub(crate) fn is_a_reasons_name(text: &str) -> bool {
    text.split('_')
        .all(|word| !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_lowercase()))
}

/// What something in front of a server answers, with no problem, where the server cannot be reached for now (command line §5, `server_unreachable`).
const IN_FRONT: [u16; 4] = [429, 502, 503, 504];

/// How long a reply to a call is waited for, in whole seconds, beyond the time for which the call asks the server to hold it (command line §6): a client that has no reply by then is given none, as `server_unreachable`.
pub const REPLY_SECONDS: u64 = 60;

/// Returns how long, in whole seconds, a client waits for the reply to a call that asks the server to hold it for `wait_seconds`: the hold, and [`REPLY_SECONDS`] beyond it (command line §6).
///
/// # Examples
///
/// ```
/// use kinegraph_output::seconds_waited;
///
/// assert_eq!(seconds_waited(0), 60);
/// assert_eq!(seconds_waited(60), 120);
/// ```
#[must_use]
pub const fn seconds_waited(wait_seconds: u32) -> u64 {
    wait_seconds as u64 + REPLY_SECONDS
}

/// A server's reply to a call, as a client reads it.
///
/// # Examples
///
/// ```
/// use kinegraph_output::ReplyRead;
/// use serde_json::Value;
///
/// assert!(matches!(ReplyRead::<Value>::of(200, b"{}"), ReplyRead::Reply(_)));
/// assert!(matches!(ReplyRead::<Value>::of(503, b"<html>"), ReplyRead::InFront));
/// assert!(matches!(ReplyRead::<Value>::of(500, b"<html>"), ReplyRead::Unread));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplyRead<R> {
    /// The call's reply, read as its type.
    Reply(R),
    /// The server's problem, carried whole.
    Problem(ProblemRead),
    /// A status that something in front of a server answers, with no problem: `server_unreachable`.
    InFront,
    /// Neither the call's reply nor a problem: `reply_unread`.
    Unread,
}

impl<R: DeserializeOwned> ReplyRead<R> {
    /// Returns what a reply of `status` whose body is `body` is.
    #[must_use]
    pub fn of(status: u16, body: &[u8]) -> Self {
        if status == 200 {
            return nesting::read_json(body).map_or(Self::Unread, Self::Reply);
        }
        match nesting::read_json::<ProblemRead>(body) {
            Ok(problem) => Self::Problem(problem),
            Err(_) if IN_FRONT.contains(&status) => Self::InFront,
            Err(_) => Self::Unread,
        }
    }
}
