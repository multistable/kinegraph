// SPDX-License-Identifier: Apache-2.0
//! A schema that the check or a run holds a value to, read by the one validator, once, and kept
//! with its validator, so that a run holds a value to it by that validator and never reads it
//! again: an
//! effect's `config`, so that each literal of a node's configuration is held to it at its
//! position (manifest §2, document §4); the schema of its port `main`, so that each example's
//! `output` is held to it (manifest §4); the `details` of each failure that it states (errors
//! §4); a schema that a node or an example states for a position of `main`, which is refused
//! where it is not one (manifest §3); a trigger's `event_schema` and the document's
//! `input_schema` (document §5), which a run holds an event and an input to (types §2.5); and a
//! transform's `value_schema` (kinds §2).
//!
//! A reference in it leads inside it: a `$ref` or a `$dynamicRef` that names another document,
//! once it is resolved against the base that the root's `$id` gives, as the validator resolves
//! it, or whose text before `#` is not empty where the root states none, is refused, so that no
//! draft's own schema, which the validator holds, is reached from a manifest or a document. What the validator does not read is refused, each case in a sentence of ours that names the schema.
//! Held by `config_is_read_by_the_validator_and_each_case_it_does_not_read_is_told`,
//! `the_schema_of_main_is_read_by_the_validator_and_each_case_it_does_not_read_is_told`,
//! `the_details_of_a_failure_are_read_by_the_validator_and_each_case_it_does_not_read_is_told`,
//! `a_root_s_id_is_told_as_no_uri_reference_or_as_refused_by_its_draft`,
//! `a_schema_that_the_validator_does_not_read_is_refused_where_a_node_states_it` and
//! `a_document_s_schema_that_the_validator_does_not_read_is_refused`.

use std::sync::Arc;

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
    /// An effect's `config`.
    Config,
    /// The schema of an effect's port `main`.
    Main,
    /// The `details` of the failure of this error type that an effect's kind states.
    Details(&'s str),
    /// A schema that a node or an example states for a position of `main`.
    Stated,
    /// The schema of an effect's port `main` with the schemas that a node or an example states
    /// for its positions put in.
    Composed,
    /// A trigger's `event_schema`.
    Event,
    /// The document's `input_schema`.
    Input,
    /// A transform's `value_schema`.
    Value,
}

impl Reading<'_> {
    /// Returns the schema's name, as it stands inside a sentence.
    fn named(self) -> String {
        match self {
            Self::Config => "\"config\"".to_owned(),
            Self::Main => "the schema of \"main\"".to_owned(),
            Self::Details(error_type) => format!("the \"details\" of {}", Value::from(error_type)),
            Self::Stated => "the stated schema".to_owned(),
            Self::Composed => "the schema of \"main\" with the stated schemas put in".to_owned(),
            Self::Event => "\"event_schema\"".to_owned(),
            Self::Input => "\"input_schema\"".to_owned(),
            Self::Value => "\"value_schema\"".to_owned(),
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
        Reading::Composed => at.clone(),
        Reading::Config
        | Reading::Main
        | Reading::Details(_)
        | Reading::Stated
        | Reading::Event
        | Reading::Input
        | Reading::Value => place,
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
                outside = Some(findings.add(located(at.key(keyword)), message));
            }
        }
    });
    if let Some(refused) = outside {
        return Err(refused);
    }
    let validator = Validator::new(&whole).map_err(|unread| {
        let (within, message) = unread_finding(&unread, schema, reading);
        let place = within
            .steps()
            .fold(at.clone(), |place, step| place.key(&step));
        findings.add(located(place), message)
    })?;
    Ok(Schema {
        written: schema.clone(),
        validator: Arc::new(validator),
    })
}

/// Returns where in `schema`, the one of `reading`, the finding of `unread` stands, and what it
/// says.
fn unread_finding(
    unread: &Unread,
    schema: &Map<String, Value>,
    reading: Reading<'_>,
) -> (Pointer, String) {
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
        Unread::Schema { at } if at.as_str() == "/$id" && !reference(schema.get("$id")) => (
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

/// Returns whether `id`, a root's `$id`, is a URI reference as the validator reads one: whether
/// the validator reads it as the `$id` of a schema of Draft 7, whose own schema says no more of
/// an `$id` than that it is text. Where the root's `$id` is one and is refused, the draft's own
/// schema refuses it, as the 2020-12 draft's refuses a fragment in it.
fn reference(id: Option<&Value>) -> bool {
    let probe =
        serde_json::json!({"$schema": "http://json-schema.org/draft-07/schema#", "$id": id});
    Validator::new(&probe).is_ok()
}
