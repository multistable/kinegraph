// SPDX-License-Identifier: Apache-2.0
//! A schema that the check or a run holds a value to, read by the one validator, once: an
//! effect's `config`, so that each literal of a node's configuration is held to it at its
//! position (manifest §2, document §4); the schema of its port `main`, so that each example's
//! `output` is held to it (manifest §4); the `details` of each failure that it states (errors
//! §4); a schema that a node or an example states for a position of `main`, which is refused
//! where it is not one (manifest §3); and a trigger's `event_schema` and the document's
//! `input_schema` (document §5), which a run holds an event and an input to (types §2.5).
//!
//! A reference in it leads inside it: a `$ref` or a `$dynamicRef` that names another document,
//! once it is resolved against the base that the root's `$id` gives, as the validator resolves
//! it, or whose text before `#` is not empty where the root states none, is refused, so that no
//! draft's own schema, which the validator holds, is reached from a manifest or a document. What the validator does not read is refused, each case in a sentence of ours that names the schema.
//! Held by `config_is_read_by_the_validator_and_each_case_it_does_not_read_is_told`,
//! `the_schema_of_main_is_read_by_the_validator_and_each_case_it_does_not_read_is_told`,
//! `the_details_of_a_failure_are_read_by_the_validator_and_each_case_it_does_not_read_is_told`,
//! `a_schema_that_the_validator_does_not_read_is_refused_where_a_node_states_it` and
//! `a_document_s_schema_that_the_validator_does_not_read_is_refused`.

use pointer::Pointer;
use serde_json::{Map, Value};
use validator::{Unread, Validator};

use crate::findings::{Findings, Refused};
use crate::lock::schemas;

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
    /// A trigger's `event_schema`.
    Event,
    /// The document's `input_schema`.
    Input,
}

impl Reading<'_> {
    /// Returns the schema's name, as it stands inside a sentence.
    fn named(self) -> String {
        match self {
            Self::Config => "\"config\"".to_owned(),
            Self::Main => "the schema of \"main\"".to_owned(),
            Self::Details(error_type) => format!("the \"details\" of {}", Value::from(error_type)),
            Self::Stated => "the stated schema".to_owned(),
            Self::Event => "\"event_schema\"".to_owned(),
            Self::Input => "\"input_schema\"".to_owned(),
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

/// Returns the validator of `schema`, the one of `reading` at `at`; refused, with a finding,
/// where a reference in it leads outside it or the validator does not read it.
pub(crate) fn validator(
    findings: &mut Findings,
    at: &Pointer,
    schema: &Map<String, Value>,
    reading: Reading<'_>,
) -> Result<Validator, Refused> {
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
                outside = Some(findings.add(at.key(keyword), message));
            }
        }
    });
    if let Some(refused) = outside {
        return Err(refused);
    }
    Validator::new(&whole).map_err(|unread| {
        let (within, message) = unread_finding(&unread, reading);
        let place = within
            .steps()
            .fold(at.clone(), |place, step| place.key(&step));
        findings.add(place, message)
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
            "A pattern is a regular expression as Rust's \"regex\" crate reads one, which has no \
             look-around and no back-reference, and this one is not."
                .to_owned(),
        ),
        Unread::Schema { at } if at.as_str() == "/$id" => (
            at.clone(),
            "The root's \"$id\" is a URI, and this one is not.".to_owned(),
        ),
        Unread::Schema { at } => (
            at.clone(),
            format!(
                "{opening} is a schema of its draft, and the draft's own schema refuses it here."
            ),
        ),
    }
}
