// SPDX-License-Identifier: Apache-2.0
//! A firing as a record holds it (record §2.2), with the attempts at its work (record §2.3).

use std::collections::BTreeSet;
use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};

use schemars::{JsonSchema, Schema};
use serde::de::{Error as _, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};

use graphs::Name;
use own_members::own_members_only;

use crate::{Error, Failure, Instant, SecretRead, Tag};

/// A firing, as a record holds it (record §2.2): one part of the record, by its node and its tag. What a firing emitted is in the record's tokens, not here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = work_whole)]
pub struct Firing {
    /// The firing's node.
    pub node: Name,
    /// The firing's tag.
    pub tag: Tag,
    /// The firing's phase, with what the phase holds.
    #[serde(flatten)]
    pub phase: Phase,
    /// For a firing whose work is done outside the machine, once its configuration was resolved: that configuration, the secrets that it reads, and the attempts at its work. Which firings hold it is the record page's rule (§2.2), kept by what writes a record.
    #[serde(flatten, deserialize_with = "work_read_whole")]
    pub work: Option<OutsideWork>,
    /// The record's number at the write that last changed the firing.
    #[serde(deserialize_with = "number::read_whole")]
    pub changed: NonZeroU64,
}

impl Firing {
    /// Returns the newest attempt at the firing's work: the last of its attempts, which [`OutsideWork::attempts`] holds in the order of their numbers; none where the firing holds no work done outside the machine, or no attempt.
    #[must_use]
    pub fn newest(&self) -> Option<&Attempt> {
        self.work.as_ref()?.attempts.last()
    }

    /// Returns the firing's newest attempt, as [`Firing::newest`] does, to change.
    pub fn newest_mut(&mut self) -> Option<&mut Attempt> {
        self.work.as_mut()?.attempts.last_mut()
    }

    /// Returns whether the firing's job is handed out (record §2.6): whether its newest attempt was handed out and has not ended. A firing with no newest attempt has no job handed out.
    #[must_use]
    pub fn handed_out(&self) -> bool {
        (self.newest())
            .is_some_and(|newest| newest.handed_out_at.is_some() && newest.ended_at.is_none())
    }

    /// Returns the firing's attempt that waits to be handed out (worker §4): its newest attempt, where that was not handed out and has not ended; none otherwise. Whether it is ready at an instant is its `ready_at`, which this does not read.
    #[must_use]
    pub fn waiting(&self) -> Option<&Attempt> {
        (self.newest()).filter(|newest| newest.handed_out_at.is_none() && newest.ended_at.is_none())
    }
}

/// A firing's phase (foundations §2.3), with what the phase holds: the instants at which the firing started and settled, the ports that a firing that succeeded made active, and the error of one that failed. It is written under the member `phase`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "phase", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum Phase {
    /// The firing waits for its work to start.
    #[schemars(title = "FiringPending")]
    Pending,
    /// Its work has started, and has not settled.
    #[schemars(title = "FiringRunning")]
    Running {
        /// The instant at which the firing started.
        started_at: Instant,
    },
    /// Its work succeeded.
    #[schemars(title = "FiringSucceeded")]
    Succeeded {
        /// The ports that it made active.
        ports: BTreeSet<Name>,
        /// The instant at which the firing started.
        started_at: Instant,
        /// The instant at which it settled.
        ended_at: Instant,
    },
    /// It failed.
    #[schemars(title = "FiringFailed")]
    Failed {
        /// Its error (errors §1).
        error: Error,
        /// The instant at which the firing started.
        started_at: Instant,
        /// The instant at which it settled.
        ended_at: Instant,
    },
    /// It did no work, and no in-edge failed.
    #[schemars(title = "FiringSkipped")]
    Skipped,
    /// It did no work, and an in-edge failed.
    #[schemars(title = "FiringUpstreamFailed")]
    UpstreamFailed,
    /// It was cancelled, whether it had started or not (foundations §2.4).
    #[schemars(title = "FiringCancelled")]
    Cancelled {
        /// The instant at which the firing started, left out where it had not.
        #[serde(skip_serializing_if = "Option::is_none")]
        started_at: Option<Instant>,
        /// The instant at which it settled.
        ended_at: Instant,
    },
}

/// The work of a firing that is done outside the machine (record §2.2).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct OutsideWork {
    /// The firing's configuration, as it was resolved when the firing started. Each position that a secret fills holds null (law 17).
    pub config: Map<String, Value>,
    /// Each read of a secret in the configuration, written as an item of a job's `secrets` is (worker §2).
    pub secrets: Vec<SecretRead>,
    /// The attempts at the firing's job, in the order of their numbers (record §2.3).
    pub attempts: Vec<Attempt>,
}

/// An attempt at a firing's work, as a record holds it (record §2.3). Its schema says that `worker` comes only with `handed_out_at`; `handed_out_at` may come with no `worker`, as at the server's own work, which no worker is handed (local §4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = worker_handed_out)]
pub struct Attempt {
    /// The attempt's number, from 1.
    pub attempt: NonZeroU32,
    /// The worker that it was handed out to, left out where it was not handed out to one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worker: Option<Worker>,
    /// The instant from which it could be handed out: for a first attempt, the instant of the step that asked for it; for another, the instant before which it must not start, which its command carried (machine §3, §5.3).
    pub ready_at: Instant,
    /// The instant at which it was handed out, left out where it was not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handed_out_at: Option<Instant>,
    /// The instant at which it ended, left out where it has not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Instant>,
    /// Where it failed: the failure as it was settled (errors §1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
}

/// The worker that an attempt was handed out to (record §2.3): the name and the build that it gave with its `take` (worker §3), which the engine shows and reads for nothing else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Worker {
    /// The worker's name.
    pub name: String,
    /// The worker's build.
    pub build: String,
}

/// Makes the schema of an attempt require `handed_out_at` where it holds `worker`, since only an attempt that was handed out names the worker that it was handed out to.
fn worker_handed_out(schema: &mut Schema) {
    schema.insert(
        "dependentRequired".to_owned(),
        json!({"worker": ["handed_out_at"]}),
    );
}

/// The members of a firing's [`OutsideWork`], which a firing holds all together or not at all.
const WORK: [&str; 3] = ["config", "secrets", "attempts"];

/// Reads a firing's work as its writer writes it, whole or not at all: none where the firing holds none of its three members, the work where it holds all three and each reads as its type, and a fault where it holds some and not all, names one of them twice, or holds one whose value does not read, `null` among them, since each member's key decides and not its value; the derive's own reading of a flattened option would give none for any such fault. Every other member that the firing leaves to it is read past, named twice or not.
fn work_read_whole<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<OutsideWork>, D::Error> {
    match deserializer.deserialize_map(WorkMembers)? {
        (None, None, None) => Ok(None),
        (Some(config), Some(secrets), Some(attempts)) => Ok(Some(OutsideWork {
            config,
            secrets,
            attempts,
        })),
        _ => Err(D::Error::custom(
            "a firing's work holds some of its members and not all",
        )),
    }
}

/// What reads the members of a firing's work out of those that the firing leaves to it, each of [`WORK`] as its type where it is there, and refuses one named twice.
struct WorkMembers;

impl<'de> Visitor<'de> for WorkMembers {
    type Value = (
        Option<Map<String, Value>>,
        Option<Vec<SecretRead>>,
        Option<Vec<Attempt>>,
    );

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the members of a firing")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let [config_key, secrets_key, attempts_key] = WORK;
        let (mut config, mut secrets, mut attempts) = (None, None, None);
        while let Some(key) = map.next_key::<String>()? {
            let twice = if key == config_key {
                config.replace(map.next_value()?).is_some()
            } else if key == secrets_key {
                secrets.replace(map.next_value()?).is_some()
            } else if key == attempts_key {
                attempts.replace(map.next_value()?).is_some()
            } else {
                map.next_value::<IgnoredAny>()?;
                false
            };
            if twice {
                return Err(A::Error::custom("a member of a firing's work named twice"));
            }
        }
        Ok((config, secrets, attempts))
    }
}

/// Makes the schema of a firing require each member of its work where it holds one, since its work is written whole or left out.
fn work_whole(schema: &mut Schema) {
    let together: Map<String, Value> = (WORK.iter())
        .map(|member| {
            let others: Vec<&str> = WORK
                .iter()
                .copied()
                .filter(|other| other != member)
                .collect();
            ((*member).to_owned(), json!(others))
        })
        .collect();
    schema.insert("dependentRequired".to_owned(), Value::Object(together));
}
