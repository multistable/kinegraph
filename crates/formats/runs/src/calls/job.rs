// SPDX-License-Identifier: Apache-2.0
//! What a worker is handed: one attempt at a job (worker §2).
//!
//! An attempt is named by the job's key and its own number, and the key, like the firing's tag, is carried as the text in which the machine writes it, so that a worker compares, hashes and sends back bytes and works nothing out. The work that the attempt is for is a closed set of cases, of which an effect's firing is the one that a worker is handed here. Worker §1 names three more: a turn of a process, which is given its state and an event beside its configuration; a job that a process asked for, which is handed the fields that an effect's firing is; and a provider's upkeep, which names a namespace in place of a kind and a firing. The fields that every case shares are written once, on the [`Job`].

use std::borrow::Cow;
use std::num::NonZeroU32;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use access::{ConnectionName, SecretName, Space};
use graphs::{KindName, KindVersion, Name};

/// One attempt at a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// The job's key (machine §4), the same for every attempt at the job, as its text is written.
    pub key: String,
    /// The attempt's number, from 1.
    pub attempt: NonZeroU32,
    /// The run's space.
    pub space: Space,
    /// The work that the attempt is for.
    pub work: Work,
    /// The instant by which the attempt must be settled, in the form of RFC 3339, in UTC and written with `Z`.
    pub deadline: String,
    /// The trace under which the runner asked for the attempt, as version `00` of the W3C's Trace Context writes it in `traceparent`.
    pub trace: String,
}

/// The work that an attempt is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Work {
    /// The work of an effect's firing.
    Effect {
        /// The kind whose code is asked for.
        kind: KindName,
        /// The kind's version.
        version: KindVersion,
        /// The run's id.
        run: String,
        /// The firing's node.
        node: Name,
        /// The firing's tag (machine §4), as its text is written.
        tag: String,
        /// The node's configuration, as it was resolved when the firing started. Each position that a secret fills holds null.
        config: Map<String, Value>,
        /// The connection that the node names, where it names one.
        connection: Option<ConnectionName>,
        /// Each read of a secret in the configuration.
        secrets: Vec<SecretRead>,
    },
}

/// A read of a secret: the secret's name, and the position in the configuration that its value fills.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SecretRead {
    /// The secret's name.
    pub name: SecretName,
    /// A JSON Pointer (RFC 6901) into `config` to the position that the value fills: a `/` and a key for each step, with `~0` for `~` and `~1` for `/`.
    #[schemars(pattern(r"^(/([^/~]|~[01])*)+$"))]
    pub at: String,
}

/// One attempt at a job, as a worker is handed it.
#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "Job")]
enum Written<'a> {
    /// An attempt at an effect's work.
    Effect(EffectJob<'a>),
}

/// An attempt at an effect's work, as a worker is handed it.
#[derive(Serialize, JsonSchema)]
struct EffectJob<'a> {
    /// The job's key (machine §4), the same for every attempt at the job. Work that must happen once is made safe to repeat by it.
    key: &'a str,
    /// The attempt's number, from 1. With `key` it names the attempt in the calls that follow.
    attempt: NonZeroU32,
    /// The kind whose code is asked for.
    kind: &'a KindName,
    /// The kind's version.
    version: &'a KindVersion,
    /// The run's id.
    run: &'a str,
    /// The firing's node.
    node: &'a Name,
    /// The firing's tag (machine §4), which a worker writes in its logs as its SHA-256.
    tag: &'a str,
    /// The run's space.
    space: &'a Space,
    /// What the work is given.
    given: Given<'a>,
    /// The connection that the node names, where it names one (providers §3).
    #[serde(skip_serializing_if = "Option::is_none")]
    connection: Option<&'a ConnectionName>,
    /// Each read of a secret in the configuration, whose value the worker puts at its position.
    secrets: &'a [SecretRead],
    /// The instant by which the attempt must be settled, in the form of RFC 3339, in UTC and written with `Z`.
    #[schemars(pattern(r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]+)?Z$"))]
    deadline: &'a str,
    /// The trace under which the runner asked for the attempt, as version `00` of the W3C's Trace Context writes it in `traceparent`: the version, the trace's id, the parent's id and the flags, in lower-case hexadecimal, joined by hyphens. The worker's spans join it.
    #[schemars(pattern(r"^00-[0-9a-f]{32}-[0-9a-f]{16}-[0-9a-f]{2}$"))]
    trace: &'a str,
}

/// What an effect's work is given.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "EffectGiven")]
struct Given<'a> {
    /// The node's configuration, as it was resolved when the firing started, the same at every attempt. Each position that a secret fills holds null.
    config: &'a Map<String, Value>,
}

impl Job {
    /// Returns the job as it is written.
    fn written(&self) -> Written<'_> {
        match &self.work {
            Work::Effect {
                kind,
                version,
                run,
                node,
                tag,
                config,
                connection,
                secrets,
            } => Written::Effect(EffectJob {
                key: &self.key,
                attempt: self.attempt,
                kind,
                version,
                run,
                node,
                tag,
                space: &self.space,
                given: Given { config },
                connection: connection.as_ref(),
                secrets,
                deadline: &self.deadline,
                trace: &self.trace,
            }),
        }
    }
}

impl Serialize for Job {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.written().serialize(serializer)
    }
}

impl JsonSchema for Job {
    fn schema_name() -> Cow<'static, str> {
        Written::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        Written::json_schema(generator)
    }
}
