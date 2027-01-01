// SPDX-License-Identifier: Apache-2.0
//! A call's body, once access's judge has taken it as one JSON object within its bounds that names no key twice (API §1; §3, step 5): held to the definition of the body in its call's published schema by the one validator, then to the one rule of a body that the schema cannot state, and only then read by its type, as access's reader of a body reads every call's.
//!
//! Each schema is the one from which its call's file is written ([`output::start_schema`], [`output::read_schema`], [`output::message_schema`]), read once, and never a second statement of it. The body is held to it, and read by its type, by access's reader of a body ([`requests::validated`], [`requests::read_as`]), which says what it refuses: `malformed` with the first violation in the validator's words, and `internal_error` for a fault of the program's own. The rule that the schema cannot state, which `start` judges between the two, is a label's text past a value's bound, counted in bytes as JSON writes the text, which [`Labels`](runs::Labels) judges and [`MalformedDetails::label_out_of_form`] places: a schema counts characters. That a message's payload is past that bound is no fault of its body, and the use case says what it is answered.

use std::sync::LazyLock;

use output::{MalformedDetails, Refusal};
use requests::{definition, read_as, validated};
use runs::{MessageBody, Read, Start};
use serde_json::{Map, Value};
use validator::Validator;

/// The validator of the body of `start`, read once from its call's published schema; none where the validator does not read it.
static START_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::start_schema(), "Start"));

/// The validator of the body of `read`, read once from its call's published schema; none where the validator does not read it.
static READ_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::read_schema(), "Read"));

/// The validator of the body of `message`, read once from its call's published schema; none where the validator does not read it.
static MESSAGE_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::message_schema(), "MessageBody"));

/// Returns the body of `start` that `body` holds: held to its schema, then to a label's bound, and then read by its type.
///
/// # Errors
///
/// [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation, or where a label's text is past a value's bound, at that label; [`Refusal::InternalError`] where the schema cannot be read, or the body passes both and its type does not read it.
pub(crate) fn start(body: &Map<String, Value>) -> Result<Start, Refusal> {
    let passed = validated(START_DEFINITION.as_ref(), "start", body)?;
    if let Some(details) = MalformedDetails::label_out_of_form(body) {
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

/// Returns the body of `message` that `body` holds: held to its schema, and then read by its type.
///
/// # Errors
///
/// [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation; [`Refusal::InternalError`] where the schema cannot be read, or the body passes it and its type does not read it.
pub(crate) fn message(body: &Map<String, Value>) -> Result<MessageBody, Refusal> {
    read_as(
        "message",
        validated(MESSAGE_DEFINITION.as_ref(), "message", body)?,
    )
}
