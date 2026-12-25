// SPDX-License-Identifier: Apache-2.0
//! A worker's call's body, once access's judge has taken it as one JSON object within its bounds that names no key twice anywhere in it (API §1; §3, step 5): its `protocol` judged first, then the body held to the definition of its call in the worker's published schema by the one validator, and only then read by its type, in one place.
//!
//! The protocol is judged before anything else of the body, in the order of API §3's step 5: a body that states a version from 2 to 4,294,967,295 is `version_unspoken`, with the versions that this build speaks, whatever else it holds; one that states 1, or that states no version that [`StatedProtocol`] tells apart, is held to its schema, which takes 1 alone. The schema is the one from which the worker's file is written ([`output::worker_schema`]), read once for each call, and never a second statement of it. A body that it refuses is `malformed` with its first violation, in the validator's order and words (types §2.5): `at`, `expected` and `found`, so no text of a reader's comes to a caller. It states all that a body of the three calls can break, so nothing is judged between it and the type. A body that the schema passes and its type does not read is a fault of the program's own, `internal_error`, and is said at the level of an error with its call alone.

use std::sync::LazyLock;

use graphs::StatedProtocol;
use machine::violated;
use output::{MalformedDetails, MalformedFound, Refusal, VersionUnspokenDetails};
use pointer::Pointer;
use runs::{Beat, Settle, Take};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use validator::Validator;

/// The validator of the body of `take`, read once from the worker's published schema; none where the validator does not read it.
static TAKE: LazyLock<Option<Validator>> = LazyLock::new(|| body_of("Take"));

/// The validator of the body of `beat`, read once from the worker's published schema; none where the validator does not read it.
static BEAT: LazyLock<Option<Validator>> = LazyLock::new(|| body_of("Beat"));

/// The validator of the body of `settle`, read once from the worker's published schema; none where the validator does not read it.
static SETTLE: LazyLock<Option<Validator>> = LazyLock::new(|| body_of("Settle"));

/// Returns the validator of the definition `definition` under the `$defs` of the worker's published schema, read within the whole schema, or none where the validator does not read it.
fn body_of(definition: &str) -> Option<Validator> {
    let at = Pointer::root().key("$defs").key(definition);
    Validator::new(&output::worker_schema()).ok()?.at(&at)
}

/// Returns the body of `take` that `body` holds.
///
/// # Errors
///
/// [`Refusal::VersionUnspoken`] where it states a protocol's version that this build does not speak; [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation; [`Refusal::InternalError`] where the schema cannot be read, or the body passes it and its type does not read it.
pub(crate) fn take(body: &Map<String, Value>) -> Result<Take, Refusal> {
    judged(&TAKE, "take", body)
}

/// Returns the body of `beat` that `body` holds.
///
/// # Errors
///
/// As [`take`] says.
pub(crate) fn beat(body: &Map<String, Value>) -> Result<Beat, Refusal> {
    judged(&BEAT, "beat", body)
}

/// Returns the body of `settle` that `body` holds.
///
/// # Errors
///
/// As [`take`] says.
pub(crate) fn settle(body: &Map<String, Value>) -> Result<Settle, Refusal> {
    judged(&SETTLE, "settle", body)
}

/// Returns what `body` of the call `call` holds: its protocol judged, then the body held to `schema`, and only then read by its type, the one place where a body is read.
fn judged<T: DeserializeOwned>(
    schema: &LazyLock<Option<Validator>>,
    call: &str,
    body: &Map<String, Value>,
) -> Result<T, Refusal> {
    if let StatedProtocol::Unspoken(unspoken) = StatedProtocol::of(body) {
        return Err(Refusal::VersionUnspoken(VersionUnspokenDetails::from(
            unspoken,
        )));
    }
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
    serde_json::from_value(value).map_err(|_| {
        log::error!("a body of `{call}` that its schema passes is not read by its type");
        Refusal::InternalError
    })
}
