// SPDX-License-Identifier: Apache-2.0
//! A call's body, once access's judge has taken it as one JSON object within its bounds that names no key twice (API §1; §3, step 5): held to the definition of the body in its call's published schema by the one validator, then to the one rule of a body that the schema cannot state, and only then read by its type, as access's reader of a body reads every call's.
//!
//! Each schema is the one from which its call's file is written ([`output::start_schema`], [`output::read_schema`]), read once, and never a second statement of it. The body is held to it, and read by its type, by access's reader of a body ([`requests::validated`], [`requests::read_as`]), which says what it refuses: `malformed` with the first violation in the validator's words, and `internal_error` for a fault of the program's own. The rule that the schema cannot state, which `start` judges between the two, is a label's text past a value's bound, counted in bytes as JSON writes the text, which [`Labels`] judges: a schema counts characters.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use found::Found;
use output::{MalformedDetails, MalformedFound, Refusal};
use pointer::Pointer;
use requests::{definition, read_as, validated};
use runs::{LabelName, Labels, Read, Start};
use serde_json::{Map, Value};
use validator::Validator;

/// The validator of the body of `start`, read once from its call's published schema; none where the validator does not read it.
static START_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::start_schema(), "Start"));

/// The validator of the body of `read`, read once from its call's published schema; none where the validator does not read it.
static READ_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::read_schema(), "Read"));

/// Returns the body of `start` that `body` holds: held to its schema, then to a label's bound, and then read by its type.
///
/// # Errors
///
/// [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation, or where a label's text is past a value's bound, at that label; [`Refusal::InternalError`] where the schema cannot be read, or the body passes both and its type does not read it.
pub(crate) fn start(body: &Map<String, Value>) -> Result<Start, Refusal> {
    let passed = validated(START_DEFINITION.as_ref(), "start", body)?;
    if let Some(details) = label_past_its_bound(body) {
        return Err(Refusal::Malformed(details));
    }
    read_as("start", passed)
}

/// Returns the body of `read` that `body` holds: held to its schema, and then read by its type.
///
/// # Errors
///
/// [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation; [`Refusal::InternalError`] where the schema cannot be read, or the body passes it and its type does not read it.
pub(crate) fn read(body: &Map<String, Value>) -> Result<Read, Refusal> {
    read_as("read", validated(READ_DEFINITION.as_ref(), "read", body)?)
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
