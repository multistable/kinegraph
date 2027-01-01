// SPDX-License-Identifier: Apache-2.0
//! The ids and the keys by which the machine knows a run and its work (machine §2, §4), each a type of its own over the text that the machine writes.
//!
//! The machine makes each key of its parts and writes it as the canonical form of the JSON list of those parts. Whoever holds one compares, hashes and sends back its text and never reads its parts out of it, so each is read back as it is written, judging nothing.
//!
//! An arrival's id is not one of the machine's: whoever sent the emission or the message gave it (machine §2), and any text is one.
//!
//! A start's key is not one of the machine's: a caller gives it, or a trigger works it out (starts §3). It is made only of a text that is not empty, and read only so: a body whose key is empty is refused, as the server refuses it (`malformed`, API §4). Nothing bounds its length but the body's (starts §3, API §1).
//!
//! A run's id, a tag and a job's key are in what a worker is handed, so the schema of the worker's calls states each, with its doc as its description: each is a string, and no part of it is read. A timer's key is in a record's `open`, a start's key in the run's own fields, and an arrival's id in a message, and the record's schema states each so too.

use graphs::digits_of;
use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest as _, Sha256};

/// A run's id: the text that names one run of a workflow, which is also the id of the occurrence that started the run (machine §2). A worker writes it in its logs as it is written, and reads no part out of it.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct RunId(pub String);

/// A firing's tag: the text that tells apart the firings of one node in one run (machine §4). It is `[]` for the root tag, and else the JSON list of the node, the port and the id of the token that made it. A worker writes it in its logs as its SHA-256 (worker §2), and reads no part out of it.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct Tag(pub String);

/// A job's key: the text that names one job of a run, the same for every attempt at it (machine §4). It is compared, hashed and sent back as it is written, and no part is read out of it. Work that must happen once is made safe to repeat by it.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct JobKey(pub String);

/// An attempt's key (machine §4), the job's key and the attempt's number: the key of `run`, and the key that `attempt_settled` names.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AttemptKey(pub String);

/// A timer's key (machine §4): the run's id, the firing, the timer's name and its number. The key of `set_timer`, and the key that `timer_fired` names.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct TimerKey(pub String);

/// An arrival's id: the text that an emission's emitter, or a message's sender, gave it (machine §2). One set of ids serves every arrival of a run (foundations §2.5), and it comes from outside the run, so it is compared as it is written, and no part is read out of it.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct ArrivalId(pub String);

/// The key of a run's end (machine §4): the run's id and the word `finish`. The key of `finish`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FinishKey(pub String);

/// A start's key: a text of at least one character (starts §3). A caller gives it, or a trigger works it out, and step 4 of a start's judging judges a trigger's (starts §2). In a space, a workflow's name and a key name at most one run for as long as its record is kept.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct StartKey(#[schemars(length(min = 1))] String);

impl StartKey {
    /// Returns the key that `text` is, or none where it is empty, which no key is. The key is written as the text that it was made from.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::StartKey;
    ///
    /// let key = StartKey::new("order-42".to_owned());
    /// assert_eq!(key.as_ref().map(StartKey::as_str), Some("order-42"));
    /// assert_eq!(StartKey::new(String::new()), None);
    /// ```
    #[must_use]
    pub fn new(text: String) -> Option<Self> {
        (!text.is_empty()).then_some(Self(text))
    }

    /// Returns the key's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for StartKey {
    /// Reads a start's key as it is written, through [`StartKey::new`], so an empty text is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(String::deserialize(deserializer)?)
            .ok_or_else(|| D::Error::custom("an empty start's key"))
    }
}

/// Returns `text`, a key of the machine's or a tag, as it is written where it is not to be read: its SHA-256, in lower-case hexadecimal, 64 digits, as [`graphs::digits_of`] writes the hash's bytes. A key or a tag may hold an id that came from outside the run, so a line of a log does not write either as it is (security §4), and the Temporal runner gives a key to Temporal as an id so (Temporal runner §4).
///
/// # Examples
///
/// ```
/// let hashed = kinegraph_runs::hashed("abc");
/// assert_eq!(hashed, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
/// ```
#[must_use]
pub fn hashed(text: &str) -> String {
    digits_of(Sha256::digest(text.as_bytes()).into())
}
