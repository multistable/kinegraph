// SPDX-License-Identifier: Apache-2.0
//! A node's shape, with what the machine reads of its work: each shape's case holds its own
//! fields, typed as the check read them, each value that may be an expression by its form and
//! each guard as an expression or a predicate; a schema as the document writes it, and, for
//! each schema that a run holds a value to, the validator that the check read it with, once.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use graphs::{ErrorType, Exhausted, Name, StatedFailure};
use serde_json::{Map, Value};
use validator::Validator;

use super::formed::{Expression, Formed, Guard};
use crate::read::Schema;

/// How a node's work is done, which is all that the machine knows of its kind, with what the
/// machine reads of that work: an author's kind states its shape in its manifest, an effect or a
/// process, one that is mounted here (manifest §1), and each of kinegraph's own has its own by the
/// rules (foundations §5; kinds §2, §4, §5, §7, §8).
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A trigger: the node that a run starts from (kinds §7).
    Trigger(Trigger),
    /// A value worked out from what came before (kinds §2).
    Transform(Transform),
    /// A choice: a node that makes some of its ports active, by its guards (kinds §2).
    Choice(Choice),
    /// A wait for a time (kinds §4).
    Wait(Wait),
    /// Work done in attempts that settles once, by a kind's code (manifest §1, kinds §8).
    Effect(Effect),
    /// Work that is one program of a runner's own, which is started for each firing and emits as it
    /// goes until an emission closes the firing: a mounted process's (manifest §1).
    Mounted(Mounted),
    /// A mailbox for messages, which has no firing: each message that it admits is a token on its
    /// port `main` (foundations §2.5, kinds §5).
    Receive(Receive),
}

/// What a trigger of `on_start` takes: a start of the workflow by its name (kinds §7).
#[derive(Debug, Clone, PartialEq)]
pub struct Trigger {
    pub(crate) event_schema: Option<Schema>,
    pub(crate) input_mapping: Option<Formed>,
}

/// What a transform works out (kinds §2).
#[derive(Debug, Clone, PartialEq)]
pub struct Transform {
    pub(crate) value: Formed,
    pub(crate) value_schema: Option<Map<String, Value>>,
}

/// What a choice chooses by: its cases, its default port and its mode (kinds §2).
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub(crate) cases: Vec<Case>,
    pub(crate) default_port: Option<Name>,
    pub(crate) mode: Mode,
}

/// A case of a choice: the port that it makes active where its guard holds (kinds §2).
#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub(crate) port: Name,
    pub(crate) when: Guard,
}

/// Which of a choice's cases make their ports active (kinds §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The first case in the list whose guard holds, `first_match`.
    FirstMatch,
    /// Every case whose guard holds, `all_matches`.
    AllMatches,
}

/// How long a wait lasts (kinds §4).
#[derive(Debug, Clone, PartialEq)]
pub struct Wait {
    pub(crate) duration_seconds: DurationSeconds,
}

/// How long a wait lasts, as its node writes `duration_seconds` (kinds §4): a literal, which the
/// check has read, or an expression, which a run works out.
#[derive(Debug, Clone, PartialEq)]
pub enum DurationSeconds {
    /// A literal: a whole number of seconds, from
    /// [`LEAST_WAIT_SECONDS`](graphs::bounds::LEAST_WAIT_SECONDS) to
    /// [`MOST_WAIT_SECONDS`](graphs::bounds::MOST_WAIT_SECONDS).
    Literal(NonZeroU32),
    /// An expression, which gives the number of seconds in a run.
    Expression(Expression),
}

/// What an effect's node does, by its kind's manifest: how its work is tried, the schema of
/// what it emits on its port `main`, and what a node of a kind that has a manifest holds
/// (document §2, manifest §1, §3).
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub(crate) retry: Retry,
    pub(crate) main_schema: Schema,
    pub(crate) manifested: Manifested,
}

/// What a mounted process's node does, by its kind's manifest: the ports that its program emits on,
/// the messages that it is handed, and what a node of a kind that has a manifest holds (manifest
/// §1, §3).
#[derive(Debug, Clone, PartialEq)]
pub struct Mounted {
    pub(crate) ports: BTreeMap<Name, Port>,
    pub(crate) messages: BTreeMap<String, Schema>,
    pub(crate) manifested: Manifested,
}

/// A port that a process's manifest states: whether it closes, how many emissions a firing makes on
/// it, and the schema of what it emits (manifest §3).
#[derive(Debug, Clone, PartialEq)]
pub struct Port {
    pub(crate) closes: bool,
    pub(crate) cap: NonZeroU32,
    pub(crate) schema: Schema,
}

/// What a receive takes messages by: its name, the schema of a message's payload, and the most
/// messages that it admits (kinds §5).
#[derive(Debug, Clone, PartialEq)]
pub struct Receive {
    pub(crate) name: Name,
    pub(crate) data_schema: Option<Schema>,
    pub(crate) cap: NonZeroU32,
}

/// What a node of a kind that has a manifest holds, whatever the shape that its manifest states:
/// how long its work may take, its configuration by form, the schema that its configuration is
/// held to, and the failures that its kind states (document §2, manifest §1, §2, errors §4).
#[derive(Debug, Clone, PartialEq)]
pub struct Manifested {
    pub(crate) timeout_seconds: NonZeroU32,
    pub(crate) configuration: BTreeMap<String, Formed>,
    pub(crate) config_schema: Schema,
    pub(crate) failures: BTreeMap<ErrorType, Failure>,
}

/// A failure that a kind states, as the check holds it once: its description, and
/// the schema of its details with the validator that read it, where the kind states them
/// (errors §4).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Failure {
    pub(crate) description: String,
    pub(crate) details: Option<Schema>,
}

/// How an effect's work is tried again, resolved once: each field as the node states it, else
/// as its kind's manifest states it, else as document §2 gives it where both leave it out. The
/// error types after which no attempt is made are not here: the check reads no stated list yet,
/// and refuses one.
#[derive(Debug, Clone, PartialEq)]
pub struct Retry {
    pub(crate) attempts: NonZeroU32,
    pub(crate) first_seconds: f64,
    pub(crate) factor: f64,
    pub(crate) exhausted: Exhausted,
    pub(crate) hold_seconds: u32,
}

impl Trigger {
    /// Returns the validator of the event that a start gives, of its `event_schema` as the
    /// document writes it, which the check read once, where the document writes one: a run
    /// holds the event to it as it enters (document §5, types §2.5).
    #[must_use]
    pub fn event_validator(&self) -> Option<&Validator> {
        self.event_schema.as_ref().map(Schema::validator)
    }

    /// Returns how the event is made the run's input, by its form, where the document writes
    /// it: a position that takes an expression (document §4).
    #[must_use]
    pub fn input_mapping(&self) -> Option<&Formed> {
        self.input_mapping.as_ref()
    }
}

impl Transform {
    /// Returns what the transform works out, by its form: a position that takes an expression
    /// (kinds §2).
    #[must_use]
    pub fn value(&self) -> &Formed {
        &self.value
    }

    /// Returns the schema that states the value's type, as the document writes it, where it
    /// writes one.
    #[must_use]
    pub fn value_schema(&self) -> Option<&Map<String, Value>> {
        self.value_schema.as_ref()
    }
}

impl Choice {
    /// Returns the cases, in the order written.
    #[must_use]
    pub fn cases(&self) -> &[Case] {
        &self.cases
    }

    /// Returns the port that is made active where no case's guard holds, where the document
    /// states one.
    #[must_use]
    pub fn default_port(&self) -> Option<&Name> {
        self.default_port.as_ref()
    }

    /// Returns the mode: what the document states, or `first_match` where it leaves it out.
    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }
}

impl Case {
    /// Returns the port that the case makes active.
    #[must_use]
    pub fn port(&self) -> &Name {
        &self.port
    }

    /// Returns the case's guard: an expression or a predicate.
    #[must_use]
    pub fn when(&self) -> &Guard {
        &self.when
    }
}

impl Wait {
    /// Returns how long the wait lasts: a whole number of seconds from
    /// [`LEAST_WAIT_SECONDS`](graphs::bounds::LEAST_WAIT_SECONDS) to
    /// [`MOST_WAIT_SECONDS`](graphs::bounds::MOST_WAIT_SECONDS), or an expression.
    #[must_use]
    pub fn duration_seconds(&self) -> &DurationSeconds {
        &self.duration_seconds
    }
}

impl Effect {
    /// Returns how the work is tried again, resolved.
    #[must_use]
    pub fn retry(&self) -> &Retry {
        &self.retry
    }

    /// Returns the validator of what the node emits on its port `main`, which the check read
    /// once, of its kind's manifest's schema, in which each position that the manifest leaves to the node with `x-stated-by` is the
    /// schema that the node's field of that name holds, or, where the node leaves the field
    /// out, `{}`, the schema of `unknown` (manifest §3, types §2.1).
    ///
    /// The check refuses, in the node's schema, a reference, a base or an anchor, which would
    /// be resolved against the root of this whole schema, and `$schema`, since the draft of such
    /// a schema is not the schema's to name; and, in the manifest's, a `$schema` that is not the
    /// one text `https://json-schema.org/draft/2020-12/schema`, whatever draft it names. It
    /// refuses `x-stated-by` in the node's schema too, so that this schema holds no position
    /// left to a node, whatever the node wrote.
    ///
    /// The validator is the manifest's, shared by the kind's nodes, where it leaves no position
    /// to the node; else this node's. A run holds what the node emits on `main` to it.
    #[must_use]
    pub fn main_validator(&self) -> &Validator {
        self.main_schema.validator()
    }

    /// Returns what the node holds as a node of any kind that has a manifest does.
    #[must_use]
    pub fn manifested(&self) -> &Manifested {
        &self.manifested
    }
}

impl Mounted {
    /// Returns the ports that the kind's manifest states, by name, and not in the order written:
    /// not `failed`, which its shape gives the node, and on which it emits an error (manifest §3).
    #[must_use]
    pub fn ports(&self) -> &BTreeMap<Name, Port> {
        &self.ports
    }

    /// Returns the messages that the kind takes, by name, each with the validator of its schema,
    /// which the check read once: a run holds a message to it as it enters (manifest §3).
    pub fn messages(&self) -> impl Iterator<Item = (&str, &Validator)> {
        (self.messages.iter()).map(|(name, schema)| (name.as_str(), schema.validator()))
    }

    /// Returns what the node holds as a node of any kind that has a manifest does.
    #[must_use]
    pub fn manifested(&self) -> &Manifested {
        &self.manifested
    }
}

impl Port {
    /// Returns whether an emission on the port is its firing's closing emission.
    #[must_use]
    pub fn closes(&self) -> bool {
        self.closes
    }

    /// Returns the most emissions that one firing makes on the port: 1 where the manifest leaves it
    /// out, as a port that closes does.
    #[must_use]
    pub fn cap(&self) -> NonZeroU32 {
        self.cap
    }

    /// Returns the validator of what the node emits on the port, each position that the manifest
    /// leaves to the node taking the node's schema, as [`Effect::main_validator`] gives it.
    #[must_use]
    pub fn validator(&self) -> &Validator {
        self.schema.validator()
    }
}

impl Receive {
    /// Returns the name that a message names the receive by, as the document writes it, which is
    /// not the node's id: no other receive of the graph has it, the case of letters ignored (kinds
    /// §5).
    #[must_use]
    pub fn name(&self) -> &Name {
        &self.name
    }

    /// Returns the validator of a message's payload, of the receive's `data_schema` as the
    /// document writes it, which the check read once, where the document writes one: a message is
    /// admitted only where its payload passes it (foundations §2.5, types §2.5).
    #[must_use]
    pub fn payload_validator(&self) -> Option<&Validator> {
        self.data_schema.as_ref().map(Schema::validator)
    }

    /// Returns the most messages that the receive admits: what the document states, or 500 where
    /// it leaves it out (foundations §2.6).
    #[must_use]
    pub fn cap(&self) -> NonZeroU32 {
        self.cap
    }
}

impl Manifested {
    /// Returns how long one attempt may take, in seconds, or the whole work of a mounted process:
    /// as the node states it, else as its kind's manifest states it, which a mounted process's
    /// always does, else [`TIMEOUT_SECONDS_LEFT_OUT`](graphs::bounds::TIMEOUT_SECONDS_LEFT_OUT)
    /// (document §2).
    #[must_use]
    pub fn timeout_seconds(&self) -> NonZeroU32 {
        self.timeout_seconds
    }

    /// Returns each field of the node's configuration, under `with`, by its form, as the check
    /// judged it by what the field's position in its kind's `config` takes (manifest §2): a
    /// literal, held to `config` at its position; an expression; or, where the field takes an
    /// expression, an object or a list in which a position holds one, each literal part of it
    /// held at its own position where a schema reaches it. A field that the node leaves out is
    /// not here, and a node that writes no `with` has none. The fields stand by name, not in the
    /// order written, so nothing that reads them may lean on that order.
    #[must_use]
    pub fn configuration(&self) -> &BTreeMap<String, Formed> {
        &self.configuration
    }

    /// Returns the validator of the kind's `config`, which the check read once, shared by the
    /// kind's nodes: a run holds the configuration, its reads resolved, to it (types §2.5).
    #[must_use]
    pub fn config_validator(&self) -> &Validator {
        self.config_schema.validator()
    }

    /// Returns the failures of the kind's own code that its manifest states, each by its error
    /// type, with its description and the schema of its details where it states one; none where
    /// the manifest states none (errors §4). The check refuses an error type that is not of its
    /// form, that does not open with the kind's namespace or that the engine makes, and details
    /// that are not the schema of an object (manifest §7, 11). The map is made at each call, of
    /// what the check holds once, beside each one's validator.
    #[must_use]
    pub fn failures(&self) -> BTreeMap<ErrorType, StatedFailure> {
        (self.failures.iter())
            .map(|(error_type, failure)| {
                let details = (failure.details.as_ref()).map(|details| details.written().clone());
                let description = failure.description.clone();
                let failure = StatedFailure {
                    description,
                    details,
                };
                (error_type.clone(), failure)
            })
            .collect()
    }

    /// Returns whether the kind's manifest states a failure of `error_type` (errors §4), as
    /// [`Manifested::failures`] holds it, without making that map.
    #[must_use]
    pub fn states(&self, error_type: &ErrorType) -> bool {
        self.failures.contains_key(error_type)
    }

    /// Returns the error types of the failures that the kind's manifest states, in their order,
    /// as [`Manifested::failures`] holds them, without making that map.
    pub fn error_types(&self) -> impl Iterator<Item = &ErrorType> {
        self.failures.keys()
    }

    /// Returns the validator of the `details` that the kind states for `error_type`, which the
    /// check read once, shared by the kind's nodes: a run holds a failure's details to it
    /// (errors §4). None where the kind states no failure of that type, or one with no details.
    #[must_use]
    pub fn details_validator(&self, error_type: &ErrorType) -> Option<&Validator> {
        let failure = self.failures.get(error_type)?;
        failure.details.as_ref().map(Schema::validator)
    }
}

impl Retry {
    /// Returns how many attempts the work gets:
    /// [`ATTEMPTS_LEFT_OUT`](graphs::bounds::ATTEMPTS_LEFT_OUT) where the node and the manifest
    /// leave it out.
    #[must_use]
    pub fn attempts(&self) -> NonZeroU32 {
        self.attempts
    }

    /// Returns the wait before the second attempt, in seconds:
    /// [`FIRST_SECONDS_LEFT_OUT`](graphs::bounds::FIRST_SECONDS_LEFT_OUT) where both leave it out.
    #[must_use]
    pub fn first_seconds(&self) -> f64 {
        self.first_seconds
    }

    /// Returns what each later wait is multiplied by:
    /// [`FACTOR_LEFT_OUT`](graphs::bounds::FACTOR_LEFT_OUT) where both leave it out.
    #[must_use]
    pub fn factor(&self) -> f64 {
        self.factor
    }

    /// Returns what follows the last failed attempt: [`Exhausted::LEFT_OUT`] where both leave it
    /// out.
    #[must_use]
    pub fn exhausted(&self) -> Exhausted {
        self.exhausted
    }

    /// Returns how long a held firing waits for a person, in seconds:
    /// [`HOLD_SECONDS_LEFT_OUT`](graphs::bounds::HOLD_SECONDS_LEFT_OUT) where both leave it out.
    #[must_use]
    pub fn hold_seconds(&self) -> u32 {
        self.hold_seconds
    }
}
