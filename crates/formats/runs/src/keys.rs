// SPDX-License-Identifier: Apache-2.0
//! The ids and the keys by which the machine knows a run and its work (machine §2, §4), each a type of its own over the text that the machine writes.
//!
//! The machine makes each key of its parts and writes it as the canonical form of the JSON list of those parts. Whoever holds one compares, hashes and sends back its text and never reads its parts out of it, so each is read back as it is written, judging nothing.

use serde::{Deserialize, Serialize};

/// A run's id, which is the id of its `started` too (machine §2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(pub String);

/// A tag (machine §4): `[]` for the root tag, and else the node, the port and the id of the token that made it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Tag(pub String);

/// A job's key (machine §4): the run's id and the firing, the same for every attempt at the job.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct JobKey(pub String);

/// An attempt's key (machine §4), the job's key and the attempt's number: the key of `run`, and the key that `attempt_settled` names.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AttemptKey(pub String);

/// A timer's key (machine §4): the run's id, the firing, the timer's name and its number. The key of `set_timer`, and the key that `timer_fired` names.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TimerKey(pub String);

/// The key of a run's end (machine §4): the run's id and the word `finish`. The key of `finish`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FinishKey(pub String);
