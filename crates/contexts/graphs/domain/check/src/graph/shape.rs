// SPDX-License-Identifier: Apache-2.0
//! A node's shape, with what the machine reads of its work: each shape's case holds its own
//! fields, typed where the check has read them; an effect's configuration by form; and as the
//! document writes them where any other value may be an expression or a guard.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use graphs::{ErrorType, Exhausted, Name, StatedFailure};
use serde_json::{Map, Value};

/// How a node's work is done, which is all that the machine knows of its kind, with what the
/// machine reads of that work: an author's kind states its shape in its manifest, one of two
/// (manifest §1), and each of kinegraph's own has its own by the rules (foundations §5; kinds
/// §2, §4, §7, §8).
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
}

/// What a trigger of `on_start` takes: a start of the workflow by its name (kinds §7).
#[derive(Debug, Clone, PartialEq)]
pub struct Trigger {
    pub(crate) event_schema: Option<Map<String, Value>>,
    pub(crate) input_mapping: Option<Value>,
}

/// What a transform works out (kinds §2).
#[derive(Debug, Clone, PartialEq)]
pub struct Transform {
    pub(crate) value: Value,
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
    pub(crate) when: Value,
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
    /// A literal: a whole number of seconds, from 1 to 2,592,000.
    Literal(NonZeroU32),
    /// An expression, as written, which gives the number of seconds in a run.
    Expression(Value),
}

/// A value by the form in which it is written (document §4), as the check judged it by what its
/// position takes (manifest §2).
#[derive(Debug, Clone, PartialEq)]
pub enum Formed {
    /// A literal, which gives itself: the check took it at a position that takes no expression.
    Literal(Value),
    /// An expression, which a run evaluates: the check took it at a position that takes one.
    Expression(Expression),
}

/// An expression: its text as written, which the check has judged to be an expression's form,
/// an object with the one key `$expr` whose value is text (document §4), and has not parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expression {
    pub(crate) text: String,
}

/// What an effect's node does, by its kind's manifest: how its work is tried, the schema of
/// what it emits on its port `main`, its configuration by form, the schema that its
/// configuration is held to, and the failures that its kind states (document §2, manifest §1,
/// §2, §3, errors §4).
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub(crate) retry: Retry,
    pub(crate) timeout_seconds: NonZeroU32,
    pub(crate) main_schema: Map<String, Value>,
    pub(crate) configuration: BTreeMap<String, Formed>,
    pub(crate) config_schema: Map<String, Value>,
    pub(crate) failures: BTreeMap<ErrorType, StatedFailure>,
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
    /// Returns the schema of the event that a start gives, as the document writes it, where
    /// it writes one.
    #[must_use]
    pub fn event_schema(&self) -> Option<&Map<String, Value>> {
        self.event_schema.as_ref()
    }

    /// Returns how the event is made the run's input, as the document writes it, where it
    /// writes it.
    #[must_use]
    pub fn input_mapping(&self) -> Option<&Value> {
        self.input_mapping.as_ref()
    }
}

impl Transform {
    /// Returns what the transform works out, as the document writes it: an expression or a
    /// literal.
    #[must_use]
    pub fn value(&self) -> &Value {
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

    /// Returns the case's guard, as the document writes it.
    #[must_use]
    pub fn when(&self) -> &Value {
        &self.when
    }
}

impl Wait {
    /// Returns how long the wait lasts: a whole number of seconds from 1 to 2,592,000, or an
    /// expression as written.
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

    /// Returns how long one attempt may take, in seconds: as the node states it, else as its
    /// kind's manifest states it, else 60 (document §2).
    #[must_use]
    pub fn timeout_seconds(&self) -> NonZeroU32 {
        self.timeout_seconds
    }

    /// Returns the schema of what the node emits on its port `main`: its kind's manifest's, in
    /// which each position that the manifest leaves to the node with `x-stated-by` is the
    /// schema that the node's field of that name holds, or, where the node leaves the field
    /// out, `{}`, the schema of `unknown` (manifest §3, types §2.1).
    ///
    /// The check refuses, in the node's schema, a reference, a base or an anchor, which would
    /// be resolved against the root of this whole schema, and `$schema`, since the draft of such
    /// a schema is not the schema's to name; and, in the manifest's, a `$schema` that is not the
    /// one text `https://json-schema.org/draft/2020-12/schema`, whatever draft it names. It
    /// refuses `x-stated-by` in the node's schema too, so that this schema holds no position
    /// left to a node, whatever the node wrote.
    #[must_use]
    pub fn main_schema(&self) -> &Map<String, Value> {
        &self.main_schema
    }

    /// Returns each field of the node's configuration, under `with`, by its form: a literal or an
    /// expression, as the check judged it by the `x-takes` of the field's position in its kind's
    /// `config`, else of `config` itself (manifest §2). A field that the node leaves out is not
    /// here, and a node that writes no `with` has none. The fields stand by name, not in the
    /// order written, so nothing that reads them may lean on that order.
    #[must_use]
    pub fn configuration(&self) -> &BTreeMap<String, Formed> {
        &self.configuration
    }

    /// Returns the kind's `config`, as its manifest writes it: the schema of an exact object, which
    /// the configuration is validated against with its reads resolved (types §2.5).
    #[must_use]
    pub fn config_schema(&self) -> &Map<String, Value> {
        &self.config_schema
    }

    /// Returns the failures of the kind's own code that its manifest states, each by its error
    /// type, with its description and the schema of its details where it states one; none where
    /// the manifest states none (errors §4). The check refuses an error type that is not of its
    /// form, that does not open with the kind's namespace or that the engine makes, and details
    /// that are not the schema of an object (manifest §7, 11).
    #[must_use]
    pub fn failures(&self) -> &BTreeMap<ErrorType, StatedFailure> {
        &self.failures
    }
}

impl Expression {
    /// Returns the expression's text, the value of its `$expr`, as written.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl Retry {
    /// Returns how many attempts the work gets: 3 where the node and the manifest leave it out.
    #[must_use]
    pub fn attempts(&self) -> NonZeroU32 {
        self.attempts
    }

    /// Returns the wait before the second attempt, in seconds: 1 where both leave it out.
    #[must_use]
    pub fn first_seconds(&self) -> f64 {
        self.first_seconds
    }

    /// Returns what each later wait is multiplied by: 2 where both leave it out.
    #[must_use]
    pub fn factor(&self) -> f64 {
        self.factor
    }

    /// Returns what follows the last failed attempt: `fail` where both leave it out.
    #[must_use]
    pub fn exhausted(&self) -> Exhausted {
        self.exhausted
    }

    /// Returns how long a held firing waits for a person, in seconds: 259,200 where both leave
    /// it out.
    #[must_use]
    pub fn hold_seconds(&self) -> u32 {
        self.hold_seconds
    }
}
