// SPDX-License-Identifier: Apache-2.0
//! An effect's `config`, read by the one validator, so that each literal of a node's
//! configuration is held to it at its position (manifest §2, document §4).
//!
//! A reference in it leads inside it: a `$ref` or a `$dynamicRef` whose text before `#` names a
//! document other than the one that the root's `$id` names, or any where the root states none,
//! is refused, so that no draft's own schema, which the validator holds, is reached from a
//! manifest. What the validator does not read is refused, each case in a sentence of ours.
//! Held by `config_is_read_by_the_validator_and_each_case_it_does_not_read_is_told`.

use pointer::Pointer;
use serde_json::{Map, Value};
use validator::{Unread, Validator};

use super::schemas;
use crate::findings::Findings;

/// Returns the validator of `config`, an effect's at `at`; none, with a finding, where a
/// reference in it leads outside it or the validator does not read it.
pub(super) fn read(
    findings: &mut Findings,
    at: &Pointer,
    config: &Map<String, Value>,
) -> Option<Validator> {
    let id = config.get("$id").and_then(Value::as_str);
    let mut outside = false;
    schemas::positions(config, at, &mut |position, at| {
        for keyword in ["$ref", "$dynamicRef"] {
            let Some(target) = position.get(keyword).and_then(Value::as_str) else {
                continue;
            };
            let document = target
                .split_once('#')
                .map_or(target, |(document, _)| document);
            if !document.is_empty() && Some(document) != id {
                let quoted = Value::from(keyword);
                let message = format!(
                    "{quoted} leads to a position of \"config\" alone, written from \"#\", and \
                     this one names another document."
                );
                findings.add(at.key(keyword), message);
                outside = true;
            }
        }
    });
    if outside {
        return None;
    }
    let read = Validator::new(&Value::Object(config.clone()));
    read.map_err(|unread| {
        let (within, message) = unread_finding(&unread);
        let place = within
            .steps()
            .fold(at.clone(), |place, step| place.key(&step));
        findings.add(place, message.to_owned());
    })
    .ok()
}

/// Returns where in `config` the finding of `unread` stands, and what it says.
fn unread_finding(unread: &Unread) -> (Pointer, &'static str) {
    match unread {
        Unread::Draft { at } if at.as_str() == "/$schema" => (
            at.clone(),
            "This build reads a schema in the 2020-12 draft or in Draft 7, and this \"$schema\" \
             names another.",
        ),
        Unread::Draft { at } => (
            at.clone(),
            "Only the root of \"config\" names its draft, and this \"$schema\" stands below it.",
        ),
        Unread::Embedded { at } => (
            at.clone(),
            "Only the root of \"config\" states \"$id\", and this one stands below it.",
        ),
        Unread::Reference => (
            Pointer::root(),
            "A \"$ref\" or a \"$dynamicRef\" in \"config\" leads nowhere inside it, and nothing \
             is fetched.",
        ),
        Unread::Pattern { at } => (
            at.clone(),
            "A pattern is a regular expression as Rust's \"regex\" crate reads one, which has no \
             look-around and no back-reference, and this one is not.",
        ),
        Unread::Schema { at } if at.as_str() == "/$id" => (
            at.clone(),
            "The root's \"$id\" is a URI, and this one is not.",
        ),
        Unread::Schema { at } => (
            at.clone(),
            "\"config\" is a schema of its draft, and the draft's own schema refuses it here.",
        ),
    }
}
