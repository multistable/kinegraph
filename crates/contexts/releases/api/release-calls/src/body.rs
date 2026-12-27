// SPDX-License-Identifier: Apache-2.0
//! The bodies of `deploy`, `plan` and `deployment`, once access's judge has taken each as one JSON object within its bound that names no key twice (API §1; §3, step 5): held to the definition of the body in the call's published schema by the one validator, then, a deployment's body, to the rules that the schema cannot state, and only then read by its type, as access's reader of a body reads the body of every call that a published schema states.
//!
//! Each schema is the one from which the call's file is written ([`output::deploy_schema`], [`output::plan_schema`], [`output::deployment_schema`]), read once, and never a second statement of it. The body is validated against it, and read by its type, by access's reader of a body ([`requests::validated`], [`requests::read_as`]), which says what it refuses: `malformed` with the first violation in the validator's words, and `internal_error` for a fault of the program's own. What a deployment is given, the body of `deploy` and of `plan`, is held between the two to two rules that a schema cannot state, each a value's bound, and is `malformed` at the place past it (types §2.5): a label's text, counted in bytes as JSON writes the text, which [`Labels`](releases::Labels) judges and [`MalformedDetails::label_past_its_bound`] places; and the evidence, counted in bytes in its canonical form and held to a value's depth (bounds §1), as the engine judges a value. What the schema passes, and the bounds, the deployment's stages judge.

use std::sync::LazyLock;

use found::Found;
use graphs::{VALUE_DEEPEST, VALUE_MOST_BYTES};
use output::{MalformedDetails, MalformedFound, Refusal};
use pointer::Pointer;
use releases::{Deploy, DeploymentBody};
use requests::{definition, read_as, validated};
use serde_json::{Map, Value};
use validator::Validator;

/// The validator of the body of `deploy`, read once from its call's published schema; none where the validator does not read it.
static DEPLOY_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::deploy_schema(), "Deploy"));

/// The validator of the body of `plan`, read once from its call's published schema; none where the validator does not read it.
static PLAN_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::plan_schema(), "Deploy"));

/// The validator of the body of `deployment`, read once from its call's published schema; none where the validator does not read it.
static DEPLOYMENT_DEFINITION: LazyLock<Option<Validator>> =
    LazyLock::new(|| definition(&output::deployment_schema(), "DeploymentBody"));

/// Returns the body of `deploy` that `body` holds: validated against its schema, held to a value's bound, and then read by its type.
///
/// # Errors
///
/// [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation, or where a label's text or the evidence is past a value's bound, at that place; [`Refusal::InternalError`] where the schema cannot be read, or the body passes it and its type does not read it.
pub(crate) fn deploy(body: &Map<String, Value>) -> Result<Deploy, Refusal> {
    given("deploy", DEPLOY_DEFINITION.as_ref(), body)
}

/// Returns the body of `plan` that `body` holds, as [`deploy`] reads one: a plan is given what a deployment is.
///
/// # Errors
///
/// As [`deploy`]'s.
pub(crate) fn plan(body: &Map<String, Value>) -> Result<Deploy, Refusal> {
    given("plan", PLAN_DEFINITION.as_ref(), body)
}

/// Returns the body of `deployment` that `body` holds: validated against its schema, and then read by its type.
///
/// # Errors
///
/// [`Refusal::Malformed`] where the schema of its body refuses it, with its first violation; [`Refusal::InternalError`] where the schema cannot be read, or the body passes it and its type does not read it.
pub(crate) fn deployment(body: &Map<String, Value>) -> Result<DeploymentBody, Refusal> {
    let passed = validated(DEPLOYMENT_DEFINITION.as_ref(), "deployment", body)?;
    read_as("deployment", passed)
}

/// Returns what a deployment is given, by the call `call`, whose body's validator is `definition`: validated, held to a value's bound, a label's text and then the evidence, and read by its type.
fn given(
    call: &str,
    definition: Option<&Validator>,
    body: &Map<String, Value>,
) -> Result<Deploy, Refusal> {
    let passed = validated(definition, call, body)?;
    if let Some(details) =
        MalformedDetails::label_past_its_bound(body).or_else(|| evidence_past_its_bound(body))
    {
        return Err(Refusal::Malformed(details));
    }
    read_as(call, passed)
}

/// Returns, where `body`'s evidence is past a value's bound, its place, `/evidence`, with what was expected there, in the engine's words for a value past its bound: first where it nests deeper than a value may, and then where its canonical form takes more bytes than a value may (bounds §1); none where it is within the bound or not given.
fn evidence_past_its_bound(body: &Map<String, Value>) -> Option<MalformedDetails> {
    let evidence = body.get("evidence")?;
    let form = canonical::canonical(evidence).ok();
    let expected = match &form {
        Some(form) if nesting::past(form, VALUE_DEEPEST).is_some() => {
            format!("a value that nests no deeper than {VALUE_DEEPEST}")
        }
        Some(form) if form.len() <= VALUE_MOST_BYTES => return None,
        Some(_) | None => {
            format!("a value of at most {VALUE_MOST_BYTES} bytes, written in its canonical form")
        }
    };
    Some(MalformedDetails {
        at: Pointer::root().key("evidence"),
        expected,
        found: MalformedFound::Kind(Found::of(evidence)),
    })
}
