// SPDX-License-Identifier: Apache-2.0
//! The body of `deploy`, once access's judge has taken it as one JSON object within its bound that names no key twice (API §1; §3, step 5): held to the definition of the body in the call's published schema by the one validator, and only then read by its type, as access's reader of a body reads the body of every call that a published schema states.
//!
//! The schema is the one from which the call's file is written ([`output::deploy_schema`]), read once, and never a second statement of it. The body is validated against it, and read by its type, by access's reader of a body ([`requests::validated`], [`requests::read_as`]), which says what it refuses: `malformed` with the first violation in the validator's words, and `internal_error` for a fault of the program's own. Nothing of the call's own stands between the two: what the schema passes, the deployment's stages judge.

use std::sync::LazyLock;

use output::Refusal;
use releases::Deploy;
use requests::{definition, read_as, validated};
use serde_json::{Map, Value};
use validator::Validator;

/// The validator of the body of `deploy`, read once from its call's published schema; none where the validator does not read it.
static DEPLOY_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::deploy_schema(), "Deploy"));

/// Returns the body of `deploy` that `body` holds: validated against its schema, and then read by its type.
///
/// # Errors
///
/// [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation; [`Refusal::InternalError`] where the schema cannot be read, or the body passes it and its type does not read it.
pub(crate) fn deploy(body: &Map<String, Value>) -> Result<Deploy, Refusal> {
    let passed = validated(DEPLOY_DEFINITION.as_ref(), "deploy", body)?;
    read_as("deploy", passed)
}
