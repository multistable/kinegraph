// SPDX-License-Identifier: Apache-2.0
//! A kind's manifest, and the lock file in which a project keeps its manifests (manifest §1 to §5, providers §2).
//!
//! A manifest is told apart by its `shape`, and each shape takes its own fields: an effect states one port, `main`; a process states its ports, and may state its messages, its state and a runner; a trigger states its event and no port. What a schema cannot say of a shape, such as that a process has a port that closes, is the check's (manifest §7).

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::{ErrorType, KindName, KindVersion, Literal, Name, Object, One, Retry, TriggerKindName};

/// What a kind states of itself, for one of its versions (manifest §1).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Manifest {
    /// A kind whose work is done in attempts and settles once.
    Effect(Effect),
    /// A kind that stays open and waits for what happens to it.
    Process(Process),
    /// A kind of event, whose node is a trigger (providers §2).
    Trigger(Trigger),
}

/// The manifest of an effect.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Effect {
    /// The version of this format, which is `1`.
    pub manifest: One,
    /// The kind's name.
    pub kind: KindName,
    /// The kind's version.
    pub version: KindVersion,
    /// What a node of the kind does, for whoever chooses it.
    pub description: String,
    /// The schema of a node's configuration: what `with` takes (manifest §2).
    pub config: Map<String, Value>,
    /// The effect's one port, `main`.
    pub ports: EffectPorts,
    /// The failures of the kind's own code, each by its error type (errors §4). Left out, its code fails in no way of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failures: Option<BTreeMap<ErrorType, StatedFailure>>,
    /// What a node of the kind takes where it leaves `retry` out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry: Option<Retry>,
    /// What a node of the kind takes where it leaves `timeout_seconds` out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub timeout_seconds: Option<u32>,
    /// Whether a node of the kind names a connection. Left out, it names none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection: Option<ConnectionField>,
    /// What the kind gives for what it is given (manifest §4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub examples: Option<Vec<Example>>,
}

/// The ports that an effect states: `main` alone. Its shape gives it `error`.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct EffectPorts {
    /// The port on which the effect's firing succeeds.
    pub main: EffectPort,
}

/// A port of an effect, which emits once.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct EffectPort {
    /// The schema of what the port emits.
    pub schema: Map<String, Value>,
}

/// The manifest of a process.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Process {
    /// The version of this format, which is `1`.
    pub manifest: One,
    /// The kind's name.
    pub kind: KindName,
    /// The kind's version.
    pub version: KindVersion,
    /// What a node of the kind does, for whoever chooses it.
    pub description: String,
    /// The schema of a node's configuration: what `with` takes (manifest §2).
    pub config: Map<String, Value>,
    /// The ports that the process emits on, by name, but for those that it leaves to its nodes (manifest §3).
    pub ports: BTreeMap<Name, ProcessPort>,
    /// The ports that each node of the kind states for itself (manifest §3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_ports: Option<NodePorts>,
    /// The kinds that each node of the kind names, whose jobs the process's turns may ask for (manifest §3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_kinds: Option<NodeKinds>,
    /// The messages that the process takes, each a schema by its name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<BTreeMap<String, Map<String, Value>>>,
    /// The schema of what a process that takes turns keeps between its turns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<Map<String, Value>>,
    /// The runner whose program the work of a mounted process is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runner: Option<Runner>,
    /// The failures of the kind's own code, each by its error type (errors §4). Left out, its code fails in no way of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failures: Option<BTreeMap<ErrorType, StatedFailure>>,
    /// What a node of the kind takes where it leaves `retry` out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry: Option<Retry>,
    /// What a node of the kind takes where it leaves `timeout_seconds` out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub timeout_seconds: Option<u32>,
    /// Whether a node of the kind names a connection. Left out, it names none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection: Option<ConnectionField>,
    /// What the kind gives for what it is given (manifest §4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub examples: Option<Vec<Example>>,
}

/// A port of a process.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct ProcessPort {
    /// The schema of what the port emits.
    pub schema: Map<String, Value>,
    /// `true` where an emission on the port is its firing's closing emission.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closes: Option<bool>,
    /// The most emissions that one firing makes on a port that does not close. Left out, the port emits once.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    pub cap: Option<u32>,
}

/// The ports that a process leaves to each of its nodes (manifest §3).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct NodePorts {
    /// The field of `config` whose items each state one port.
    pub stated_by: String,
    /// The schema of what each such port emits.
    pub schema: Map<String, Value>,
}

/// The kinds that a process that takes turns leaves to each of its nodes (manifest §3).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct NodeKinds {
    /// The field of `config` whose items each name one kind.
    pub stated_by: String,
}

/// A runner whose program the work of a mounted process is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Runner {
    /// The Temporal runner.
    Temporal,
}

/// Whether a node of a kind writes `connection` (providers §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionField {
    /// A node of the kind names a connection.
    Required,
    /// A node of the kind may name a connection.
    Optional,
}

/// The manifest of a kind of event (providers §2).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Trigger {
    /// The version of this format, which is `1`.
    pub manifest: One,
    /// The kind's name, which has a namespace.
    pub kind: TriggerKindName,
    /// The kind's version.
    pub version: KindVersion,
    /// What an event of the kind is, for whoever chooses it.
    pub description: String,
    /// The schema of what a node writes under `with` to say which events it wants.
    pub config: Map<String, Value>,
    /// The schema of the event.
    pub event: Map<String, Value>,
    /// Whether a node of the kind names a connection. Left out, it names none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection: Option<ConnectionField>,
}

/// What a kind states of one failure of its own code (errors §4).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct StatedFailure {
    /// What went wrong where the kind fails so, for whoever reads the error.
    pub description: String,
    /// The schema of the error's `details`, which is an object's. Left out, the error has no `details`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Map<String, Value>>,
}

/// What a kind gives for what it is given: a configuration, a port and what the port gave (manifest §4).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Example {
    /// A configuration whose reads are resolved, so it holds no expression: an object of literals.
    pub with: Object<Literal>,
    /// The port, one of the kind's own or one that the example's own `with` states.
    pub port: Name,
    /// What the port gave.
    pub output: Value,
}

/// What a position of `config` takes, as its schema says with the keyword `x-takes` (manifest §2): one of three words. A position that the keyword does not cover takes a literal alone. A schema is an object of any members, so no type of a manifest holds this: whoever writes the keyword into a schema, or reads it out of one, does so by this set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// A literal or an expression.
    Expression,
    /// A literal, a template or an expression.
    Template,
    /// The read of a secret, alone.
    Secret,
}

impl Takes {
    /// Every word that `x-takes` writes, in the order of manifest §2's table.
    pub const ALL: [Self; 3] = [Self::Expression, Self::Template, Self::Secret];

    /// Returns the word, as `x-takes` writes it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Expression => "expression",
            Self::Template => "template",
            Self::Secret => "secret",
        }
    }

    /// Returns what `text` says that a position takes, or none where it is none of the three words.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::Takes;
    ///
    /// assert_eq!(Takes::written("template"), Some(Takes::Template));
    /// assert_eq!(Takes::written("literal"), None);
    /// ```
    #[must_use]
    pub fn written(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|takes| takes.word() == text)
    }
}

/// The file in which a project keeps the manifests of its kinds, `kinds.lock.json` (manifest §5).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct LockFile {
    /// The version of this format, which is `1`.
    pub lock: One,
    /// One manifest for each kind and version, sorted by kind and then by version, each compared as text.
    pub kinds: Vec<Manifest>,
}
