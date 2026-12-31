// SPDX-License-Identifier: Apache-2.0
//! A schema that the check or a run holds a value to, read by the one validator, once, and kept
//! with its validator, so that a run holds a value to it by that validator and never reads it
//! again: a kind's `config`, so that each literal of a node's configuration is held to it at its
//! position (manifest §2, document §4); the schema of each of its ports, so that each example's
//! `output` is held to it (manifest §4); the `details` of each failure that it states (errors
//! §4); the schema of each message that a process takes (manifest §3), which a graph gives with
//! the work of its node; a schema that a node or an example states for a position of a port,
//! which is refused where it is not one (manifest §3); a trigger's `event_schema` and the
//! document's `input_schema` (document §5), which a run holds an event and an input to (types
//! §2.5); a transform's `value_schema` (kinds §2); and a receive's `data_schema`, which the payload
//! of each message that it admits passes (kinds §5).
//!
//! A reference in it leads inside it: a `$ref` or a `$dynamicRef` that names another document,
//! once it is resolved against the base that the root's `$id` gives, as the validator resolves
//! it, or whose text before `#` is not empty where the root states none, is refused, so that no
//! draft's own schema, which the validator holds, is reached from a manifest or a document. What
//! the validator does not read is refused, each case in a sentence of ours that names the schema.
//! Held by `config_is_read_by_the_validator_and_each_case_it_does_not_read_is_told`,
//! `the_schema_of_main_is_read_by_the_validator_and_each_case_it_does_not_read_is_told`,
//! `the_details_of_a_failure_are_read_by_the_validator_and_each_case_it_does_not_read_is_told`,
//! `a_root_s_id_is_told_as_no_uri_reference_or_as_refused_by_its_draft`,
//! `each_port_s_schema_is_read_and_may_leave_positions_to_the_node`,
//! `each_message_of_a_mounted_process_has_a_schema_that_is_read`,
//! `a_schema_that_the_validator_does_not_read_is_refused_where_a_node_states_it` and
//! `a_document_s_schema_that_the_validator_does_not_read_is_refused`.

use std::sync::Arc;

use graphs::Rule;
use pointer::Pointer;
use serde_json::{Map, Value};
use validator::{Unread, Validator};

use crate::findings::{Findings, Refused};
use crate::lock::schemas;

/// A schema as written, with the validator that read it once. A kind's nodes share its
/// validators, not copies of them: a validator's clone copies the schema that it holds. Two are
/// equal where they were written alike, as two manifests are: the validator is read of what is
/// written.
#[derive(Debug, Clone)]
pub(crate) struct Schema {
    /// The schema, as written.
    written: Map<String, Value>,
    /// The validator that read it.
    validator: Arc<Validator>,
}

impl PartialEq for Schema {
    fn eq(&self, other: &Self) -> bool {
        self.written == other.written
    }
}

impl Schema {
    /// Returns the schema, as written.
    pub(crate) fn written(&self) -> &Map<String, Value> {
        &self.written
    }

    /// Returns the validator that read it.
    pub(crate) fn validator(&self) -> &Validator {
        &self.validator
    }
}

/// A schema that the check reads, as its findings name it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Reading<'s> {
    /// A kind's `config`.
    Config,
    /// The schema of a kind's port of this name.
    Port(&'s str),
    /// The `details` of the failure of this error type that a kind states.
    Details(&'s str),
    /// The schema of the message of this name that a process takes.
    Message(&'s str),
    /// A schema that a node or an example states for a position of a port.
    Stated,
    /// The schema of a kind's port of this name with the schemas that a node or an example states
    /// for its positions put in.
    Composed(&'s str),
    /// A trigger's `event_schema`.
    Event,
    /// The document's `input_schema`.
    Input,
    /// A transform's `value_schema`.
    Value,
    /// A receive's `data_schema`.
    Data,
}

impl Reading<'_> {
    /// Returns the schema's name, as it stands inside a sentence.
    fn named(self) -> String {
        match self {
            Self::Config => "\"config\"".to_owned(),
            Self::Port(port) => format!("the schema of {}", Value::from(port)),
            Self::Details(error_type) => format!("the \"details\" of {}", Value::from(error_type)),
            Self::Message(name) => format!("the schema of the message {}", Value::from(name)),
            Self::Stated => "the stated schema".to_owned(),
            Self::Composed(port) => format!(
                "the schema of {} with the stated schemas put in",
                Value::from(port)
            ),
            Self::Event => "\"event_schema\"".to_owned(),
            Self::Input => "\"input_schema\"".to_owned(),
            Self::Value => "\"value_schema\"".to_owned(),
            Self::Data => "\"data_schema\"".to_owned(),
        }
    }

    /// Returns the schema's name, as a sentence opens with it.
    fn opening(self) -> String {
        let named = self.named();
        match named.strip_prefix("the ") {
            Some(rest) => format!("The {rest}"),
            None => named,
        }
    }
}

/// Returns `schema`, the one of `reading` at `at`, with its validator; refused, with a finding,
/// where a reference in it leads outside it or the validator does not read it. The finding of
/// [`Reading::Composed`] stands at `at`, the configuration that states the schemas put in,
/// since none of its places is written anywhere.
pub(crate) fn schema(
    findings: &mut Findings,
    at: &Pointer,
    schema: &Map<String, Value>,
    reading: Reading<'_>,
) -> Result<Schema, Refused> {
    let located = |place: Pointer| match reading {
        Reading::Composed(_) => at.clone(),
        Reading::Config
        | Reading::Port(_)
        | Reading::Details(_)
        | Reading::Message(_)
        | Reading::Stated
        | Reading::Event
        | Reading::Input
        | Reading::Value
        | Reading::Data => place,
    };
    let whole = Value::Object(schema.clone());
    let mut outside = None;
    schemas::positions(schema, at, &mut |position, at| {
        for keyword in ["$ref", "$dynamicRef"] {
            let Some(target) = position.get(keyword).and_then(Value::as_str) else {
                continue;
            };
            if validator::names_another_document(&whole, target) {
                let quoted = Value::from(keyword);
                let message = format!(
                    "{quoted} leads to a position of {} alone, and this one names another \
                     document.",
                    reading.named()
                );
                let place = located(at.key(keyword));
                outside = Some(findings.add(place, Rule::SchemaUnread, message));
            }
        }
    });
    if let Some(refused) = outside {
        return Err(refused);
    }
    let validator = Validator::new(&whole).map_err(|unread| {
        let (within, message) = unread_finding(&unread, reading);
        let place = within
            .steps()
            .fold(at.clone(), |place, step| place.key(&step));
        findings.add(located(place), Rule::SchemaUnread, message)
    })?;
    Ok(Schema {
        written: schema.clone(),
        validator: Arc::new(validator),
    })
}

/// Returns where in the schema of `reading` the finding of `unread` stands, and what it says.
fn unread_finding(unread: &Unread, reading: Reading<'_>) -> (Pointer, String) {
    let (named, opening) = (reading.named(), reading.opening());
    match unread {
        Unread::Draft { at } if at.as_str() == "/$schema" => (
            at.clone(),
            "This build reads a schema in the 2020-12 draft or in Draft 7, and this \"$schema\" \
             names another."
                .to_owned(),
        ),
        Unread::Draft { at } => (
            at.clone(),
            format!(
                "Only the root of {named} names its draft, and this \"$schema\" stands below it."
            ),
        ),
        Unread::Embedded { at } => (
            at.clone(),
            format!("Only the root of {named} states \"$id\", and this one stands below it."),
        ),
        Unread::Reference => (
            Pointer::root(),
            format!(
                "A \"$ref\" or a \"$dynamicRef\" in {named} leads nowhere inside it, and nothing \
                 is fetched."
            ),
        ),
        Unread::Pattern { at } => (
            at.clone(),
            "A pattern is a regular expression that Rust's \"regex\" crate builds, which has no \
             look-around and no back-reference and is within the size that the crate builds, and \
             the crate does not build this one."
                .to_owned(),
        ),
        Unread::Id { at } => (
            at.clone(),
            "The root's \"$id\" is a URI reference, and this one is not.".to_owned(),
        ),
        Unread::Schema { at } => (
            at.clone(),
            format!(
                "{opening} is a schema of its draft, and the draft's own schema refuses it here."
            ),
        ),
    }
}
