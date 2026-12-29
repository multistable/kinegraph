// SPDX-License-Identifier: Apache-2.0
//! What a worker is handed: one attempt at a job (worker §2).
//!
//! An attempt is named by the job's key and its own number. The key, the run's id and the firing's tag are each a type of their own over the text in which the machine writes it, and a worker reads no part out of any of them: it sends the key back as it was handed it, and writes the run's id in its logs as it is written and the tag as its SHA-256 (worker §2). The deadline is an [`Instant`], written in its one form. The work that the attempt is for is a closed set of cases, of which an effect's firing is the one that a worker is handed here. Worker §1 names three more: a turn of a process, which is given its state and an event beside its configuration; a job that a process asked for, which is handed the fields that an effect's firing is; and a provider's upkeep, which names a namespace in place of a kind and a firing. The fields that every case shares are written once, on the [`Job`].
//!
//! A job is written through a form of its own, which borrows from it, and read through the same form, which then owns what it holds: so it is read as it is written, and a member that it does not know is read past (API §9). Its `attempt` is read as the whole number where it is written with a zero fraction (types §2.6).

use std::borrow::Cow;
use std::num::{NonZeroU32, NonZeroU64, NonZeroU128};

use pointer::Pointer;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use access::{ConnectionName, SecretName, Space};
use graphs::{KindName, KindVersion, Name};

use crate::{Attempt, Instant, JobKey, RunId, Tag, hashed};

/// One attempt at a job, as a worker is handed it (worker §2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// The job's key (machine §4), the same for every attempt at the job.
    pub key: JobKey,
    /// The attempt's number, from 1.
    pub attempt: NonZeroU32,
    /// The run's space.
    pub space: Space,
    /// The work that the attempt is for.
    pub work: Work,
    /// The instant by which the attempt must be settled.
    pub deadline: Instant,
    /// The trace under which the runner asked for the attempt, as version `00` of the W3C's Trace Context writes it in `traceparent`.
    pub trace: String,
}

/// Returns the trace of a job whose trace's id is `trace_id` and whose parent's id is `parent_id`, as version `00` of the W3C's Trace Context writes it in `traceparent`, with the flags `00`: the text that a job's `trace` holds, of the pattern `^00-[0-9a-f]{32}-[0-9a-f]{16}-[0-9a-f]{2}$` that its schema states. Each id is written in lower-case hexadecimal, 32 digits of the trace's and 16 of the parent's, with its leading zeros; neither is zero, which Trace Context takes for no id. The ids are the runner's to draw.
///
/// # Examples
///
/// ```
/// use std::num::{NonZeroU64, NonZeroU128};
///
/// use kinegraph_runs::trace_of;
///
/// let ones = trace_of(NonZeroU128::MIN, NonZeroU64::MIN);
/// assert_eq!(ones, format!("00-{}1-{}1-00", "0".repeat(31), "0".repeat(15)));
/// let most = trace_of(NonZeroU128::MAX, NonZeroU64::MAX);
/// assert_eq!(most, format!("00-{}-{}-00", "f".repeat(32), "f".repeat(16)));
/// ```
#[must_use]
pub fn trace_of(trace_id: NonZeroU128, parent_id: NonZeroU64) -> String {
    format!("00-{trace_id:032x}-{parent_id:016x}-00")
}

/// Returns how a line of a log names the attempt that `job` is for: its run, its node and its tag's SHA-256 (security §4), as [`hashed`] writes it.
///
/// A job's key holds its tag, and a tag may hold an id from outside the run, so no line writes either as it is, nor anything else of the job.
#[must_use]
pub fn named(job: &Job) -> String {
    let Work::Effect {
        kind: _,
        version: _,
        run,
        node,
        tag,
        config: _,
        connection: _,
        secrets: _,
    } = &job.work;
    format!("run `{}`, node `{}`, tag {}", run.0, node.0, hashed(&tag.0))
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
        run: RunId,
        /// The firing's node.
        node: Name,
        /// The firing's tag (machine §4).
        tag: Tag,
        /// The node's configuration, as it was resolved when the firing started. Each position that a secret fills holds null.
        config: Map<String, Value>,
        /// The connection that the node names, where it names one.
        connection: Option<ConnectionName>,
        /// Each read of a secret in the configuration.
        secrets: Vec<SecretRead>,
    },
}

/// A read of a secret: the secret's name, and the position in the configuration that its value fills, which is never the whole configuration, so a read at the whole is refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SecretRead {
    /// The secret's name.
    name: SecretName,
    /// A JSON Pointer (RFC 6901) into `config` to the position that the value fills, which is never the whole configuration, and so never empty.
    #[schemars(length(min = 1))]
    at: Pointer,
}

impl SecretRead {
    /// Returns the read of the secret `name` at the position `at` in the configuration, or none where `at` is the whole configuration, which a secret never fills. It is the one way to make a read of a secret, and a read is read through it.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::{Pointer, SecretRead};
    ///
    /// let name = "shop_key".parse().unwrap();
    /// assert!(SecretRead::new(name, Pointer::root()).is_none());
    /// ```
    #[must_use]
    pub fn new(name: SecretName, at: Pointer) -> Option<Self> {
        (!at.as_str().is_empty()).then_some(Self { name, at })
    }

    /// Returns the secret's name.
    #[must_use]
    pub const fn name(&self) -> &SecretName {
        &self.name
    }

    /// Returns the position in the configuration that the secret's value fills.
    #[must_use]
    pub const fn at(&self) -> &Pointer {
        &self.at
    }
}

/// A read of a secret as it is written, before [`SecretRead::new`] judges its position. A
/// refusal of its form names the type that is read, never this one.
#[derive(Deserialize)]
#[serde(expecting = "struct SecretRead")]
struct Unchecked {
    /// The secret's name.
    name: SecretName,
    /// The position that the value fills.
    at: Pointer,
}

impl<'de> Deserialize<'de> for SecretRead {
    /// Reads a read of a secret through [`SecretRead::new`], and refuses one at the whole configuration.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let read = Unchecked::deserialize(deserializer)?;
        Self::new(read.name, read.at).ok_or_else(|| {
            D::Error::custom(
                "a secret fills a position inside the configuration, never the whole of it",
            )
        })
    }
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
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(expecting = "a job")]
struct EffectJob<'a> {
    /// The job's key (machine §4), the same for every attempt at the job. Work that must happen once is made safe to repeat by it.
    key: Cow<'a, JobKey>,
    /// The attempt's number, from 1. With `key` it names the attempt in the calls that follow.
    #[serde(deserialize_with = "number::read_whole")]
    attempt: NonZeroU32,
    /// The kind whose code is asked for.
    kind: Cow<'a, KindName>,
    /// The kind's version.
    version: Cow<'a, KindVersion>,
    /// The run's id.
    run: Cow<'a, RunId>,
    /// The firing's node.
    node: Cow<'a, Name>,
    /// The firing's tag (machine §4), which a worker writes in its logs as its SHA-256.
    tag: Cow<'a, Tag>,
    /// The run's space.
    space: Cow<'a, Space>,
    /// What the work is given.
    given: Given<'a>,
    /// The connection that the node names, where it names one (providers §3).
    #[serde(skip_serializing_if = "Option::is_none")]
    connection: Option<Cow<'a, ConnectionName>>,
    /// Each read of a secret in the configuration, whose value the worker puts at its position.
    secrets: Cow<'a, [SecretRead]>,
    /// The instant by which the attempt must be settled, in the form of RFC 3339, in UTC and written with `Z`.
    deadline: Instant,
    /// The trace under which the runner asked for the attempt, as version `00` of the W3C's Trace Context writes it in `traceparent`: the version, the trace's id, the parent's id and the flags, in lower-case hexadecimal, joined by hyphens. The worker's spans join it.
    #[schemars(pattern(r"^00-[0-9a-f]{32}-[0-9a-f]{16}-[0-9a-f]{2}$"))]
    trace: Cow<'a, str>,
}

/// What an effect's work is given.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EffectGiven")]
struct Given<'a> {
    /// The node's configuration, as it was resolved when the firing started, the same at every attempt. Each position that a secret fills holds null.
    config: Cow<'a, Map<String, Value>>,
}

impl Job {
    /// Returns the job that a worker is handed for `attempt`, an attempt of the run `run` of `space` handed out under `trace`, which must be settled by `deadline` (worker §2): the attempt as the step that asked for it wrote it, which names no connection. Each runner makes the job that it hands out so, so that a worker is handed the same under either, field for field (worker §5).
    #[must_use]
    pub fn handed_out(
        space: &Space,
        run: &RunId,
        attempt: &Attempt,
        deadline: Instant,
        trace: String,
    ) -> Self {
        Self {
            key: attempt.job.clone(),
            attempt: attempt.attempt,
            space: space.clone(),
            work: Work::Effect {
                kind: attempt.kind.clone(),
                version: attempt.version.clone(),
                run: run.clone(),
                node: attempt.node.clone(),
                tag: attempt.tag.clone(),
                config: attempt.config.clone(),
                connection: None,
                secrets: attempt.secrets.clone(),
            },
            deadline,
            trace,
        }
    }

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
                key: Cow::Borrowed(&self.key),
                attempt: self.attempt,
                kind: Cow::Borrowed(kind),
                version: Cow::Borrowed(version),
                run: Cow::Borrowed(run),
                node: Cow::Borrowed(node),
                tag: Cow::Borrowed(tag),
                space: Cow::Borrowed(&self.space),
                given: Given {
                    config: Cow::Borrowed(config),
                },
                connection: connection.as_ref().map(Cow::Borrowed),
                secrets: Cow::Borrowed(secrets),
                deadline: self.deadline,
                trace: Cow::Borrowed(&self.trace),
            }),
        }
    }
}

impl Written<'_> {
    /// Returns the job that the form holds, which then owns all of it.
    fn job(self) -> Job {
        match self {
            Self::Effect(job) => Job {
                key: job.key.into_owned(),
                attempt: job.attempt,
                space: job.space.into_owned(),
                work: Work::Effect {
                    kind: job.kind.into_owned(),
                    version: job.version.into_owned(),
                    run: job.run.into_owned(),
                    node: job.node.into_owned(),
                    tag: job.tag.into_owned(),
                    config: job.given.config.into_owned(),
                    connection: job.connection.map(Cow::into_owned),
                    secrets: job.secrets.into_owned(),
                },
                deadline: job.deadline,
                trace: job.trace.into_owned(),
            },
        }
    }
}

impl<'de> Deserialize<'de> for Written<'_> {
    /// Reads the form of its one case, an effect's work, so that a refusal names what in that form is wrong.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        EffectJob::deserialize(deserializer).map(Self::Effect)
    }
}

impl Serialize for Job {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.written().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Job {
    /// Reads a job through the form that it is written in, so each of its names, its instant and each read of a secret is read through the reader that makes it.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Written::deserialize(deserializer).map(Written::job)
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
