// SPDX-License-Identifier: Apache-2.0
//! A worker's call's body, once access's judge has taken it as one JSON object within its bounds that names no key twice anywhere in it (API §1; §3, step 5): its `protocol` judged first, then the body held to the definition of its call in the worker's published schema by the one validator, and only then read by its type, as access's reader of a body reads every call's.
//!
//! The protocol is judged before anything else of the body, in the order of API §3's step 5: a body that states a version from 2 to 4,294,967,295 is `version_unspoken`, with the versions that this build speaks, whatever else it holds; one that states 1, or that states no version that [`StatedProtocol`] tells apart, is held to its schema, which takes 1 alone. The schema is the one from which the worker's file is written ([`output::worker_schema`]), read once for each call, and never a second statement of it. The body is held to it, and read by its type, by access's reader of a body ([`requests::validated`], [`requests::read_as`]), which says what it refuses: `malformed` with the first violation in the validator's words, and `internal_error` for a fault of the program's own. The schema states all that a body of the three calls can break, so nothing of a call's own stands between the two.

use std::sync::LazyLock;

use graphs::StatedProtocol;
use output::{Refusal, VersionUnspokenDetails};
use requests::{definition, read_as, validated};
use runs::{Beat, Settle, Take};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use validator::Validator;

/// The validator of the body of `take`, read once from the worker's published schema; none where the validator does not read it.
static TAKE_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::worker_schema(), "Take"));

/// The validator of the body of `beat`, read once from the worker's published schema; none where the validator does not read it.
static BEAT_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::worker_schema(), "Beat"));

/// The validator of the body of `settle`, read once from the worker's published schema; none where the validator does not read it.
static SETTLE_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::worker_schema(), "Settle"));

/// Returns the body of `take` that `body` holds.
///
/// # Errors
///
/// [`Refusal::VersionUnspoken`] where it states a protocol's version that this build does not speak; [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation; [`Refusal::InternalError`] where the schema cannot be read, or the body passes it and its type does not read it.
pub(crate) fn take(body: &Map<String, Value>) -> Result<Take, Refusal> {
    judged(&TAKE_DEFINITION, "take", body)
}

/// Returns the body of `beat` that `body` holds.
///
/// # Errors
///
/// As [`take`] says.
pub(crate) fn beat(body: &Map<String, Value>) -> Result<Beat, Refusal> {
    judged(&BEAT_DEFINITION, "beat", body)
}

/// Returns the body of `settle` that `body` holds.
///
/// # Errors
///
/// As [`take`] says.
pub(crate) fn settle(body: &Map<String, Value>) -> Result<Settle, Refusal> {
    judged(&SETTLE_DEFINITION, "settle", body)
}

/// Returns what `body` of the call `call` holds: its protocol judged, then the body held to `definition` and read by its type.
fn judged<T: DeserializeOwned>(
    definition: &LazyLock<Option<Validator>>,
    call: &str,
    body: &Map<String, Value>,
) -> Result<T, Refusal> {
    if let StatedProtocol::Unspoken(unspoken) = StatedProtocol::of(body) {
        return Err(Refusal::VersionUnspoken(VersionUnspokenDetails::from(
            unspoken,
        )));
    }
    read_as(call, validated(definition.as_ref(), call, body)?)
}
