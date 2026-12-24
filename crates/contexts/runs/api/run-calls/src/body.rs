// SPDX-License-Identifier: Apache-2.0
//! A call's body, once access's judge has taken it as one JSON object within its bounds that names no key twice (API §1; §3, step 5): held to the definition of the body in its call's published schema by the one validator, then to the one rule of a body that the schema cannot state, and only then read by its type, in one place.
//!
//! Each schema is the one from which its call's file is written ([`output::start_schema`], [`output::read_schema`]), read once, and never a second statement of it. A body that it refuses is `malformed` with its first violation, in the validator's order and words (types §2.5): `at`, `expected` and `found`, so no text of a reader's comes to a caller. The rule that the schema cannot state is a label's text past a value's bound, counted in bytes as JSON writes the text, which [`Labels`] judges: a schema counts characters. A body that both pass and its type does not read is a fault of the program's own, `internal_error`, and is said at the level of an error with its call alone.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use found::Found;
use machine::violated;
use output::{MalformedDetails, MalformedFound, Refusal};
use pointer::Pointer;
use runs::{LabelName, Labels, Read, Start};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use validator::Validator;

/// The validator of the body of `start`, read once from its call's published schema; none where the validator does not read it.
static START: LazyLock<Option<Validator>> =
    LazyLock::new(|| body_of(&output::start_schema(), "Start"));

/// The validator of the body of `read`, read once from its call's published schema; none where the validator does not read it.
static READ: LazyLock<Option<Validator>> =
    LazyLock::new(|| body_of(&output::read_schema(), "Read"));

/// Returns the validator of the definition `definition` under the `$defs` of `schema`, read within the whole schema, or none where the validator does not read it.
fn body_of(schema: &Value, definition: &str) -> Option<Validator> {
    let at = Pointer::root().key("$defs").key(definition);
    Validator::new(schema).ok()?.at(&at)
}

/// Returns the body of `start` that `body` holds.
///
/// # Errors
///
/// [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation, or where a label's text is past a value's bound, at that label; [`Refusal::InternalError`] where the schema cannot be read, or the body passes both and its type does not read it.
pub(crate) fn start(body: &Map<String, Value>) -> Result<Start, Refusal> {
    judged(&START, "start", body, label_past_its_bound)
}

/// Returns the body of `read` that `body` holds.
///
/// # Errors
///
/// [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation; [`Refusal::InternalError`] where the schema cannot be read, or the body passes it and its type does not read it.
pub(crate) fn read(body: &Map<String, Value>) -> Result<Read, Refusal> {
    judged(&READ, "read", body, |_| None)
}

/// Returns what `body` of the call `call` holds, held to `schema` and then to `beyond`, what its schema cannot state, and only then read by its type: the one place where a body is read.
fn judged<T: DeserializeOwned>(
    schema: &LazyLock<Option<Validator>>,
    call: &str,
    body: &Map<String, Value>,
    beyond: impl FnOnce(&Map<String, Value>) -> Option<MalformedDetails>,
) -> Result<T, Refusal> {
    let Some(schema) = LazyLock::force(schema) else {
        log::error!("the published schema of the body of `{call}` is not read by the validator");
        return Err(Refusal::InternalError);
    };
    let value = Value::Object(body.clone());
    if let Some(violation) = violated(schema, &value) {
        return Err(Refusal::Malformed(MalformedDetails {
            at: violation.at,
            expected: violation.expected,
            found: MalformedFound::Kind(violation.found),
        }));
    }
    if let Some(details) = beyond(body) {
        return Err(Refusal::Malformed(details));
    }
    serde_json::from_value(value).map_err(|_| {
        log::error!("a body of `{call}` that its schema passes is not read by its type");
        Refusal::InternalError
    })
}

/// Returns what a label's text past a value's bound is said to have expected, in the manner of the validator's words for a text's length (types §2.5).
fn within_the_bound() -> String {
    format!(
        "text of at most {} bytes, written as JSON with its quotes",
        Labels::MOST_TEXT_BYTES
    )
}

/// Returns where the first label of `body`, in the order of the names, whose text [`Labels`] holds past a value's bound stands, with what was expected there; none where no text is. It reads a body that the schema passed, so each name is a label's and each text a text; one that is not is left to the type's reading.
fn label_past_its_bound(body: &Map<String, Value>) -> Option<MalformedDetails> {
    let labels = body.get("labels")?.as_object()?;
    let mut named: Vec<(&String, &str)> = (labels.iter())
        .filter_map(|(name, text)| Some((name, text.as_str()?)))
        .collect();
    named.sort_unstable();
    let (name, _) = named.into_iter().find(|(name, text)| {
        name.parse::<LabelName>()
            .is_ok_and(|label| Labels::new(BTreeMap::from([(label, (*text).to_owned())])).is_none())
    })?;
    Some(MalformedDetails {
        at: Pointer::root().key("labels").key(name),
        expected: within_the_bound(),
        found: MalformedFound::Kind(Found::String),
    })
}
