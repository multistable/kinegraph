// SPDX-License-Identifier: Apache-2.0
//! What a call takes of a body that the judge admitted, the rest of the fifth step (API §3): the body validated against the definition of its call's body in a published schema, by the one validator, and only then read by its type. A call whose body a published schema states under `$defs` reads it here, in two steps, so that a call that judges something of its own puts it before the first or between the two; `whoami`, whose body holds no member and has no definition of its own, reads its own.
//!
//! [`definition`] gives the validator of a definition under the `$defs` of a published schema, read within the whole schema, so that a reference to another definition is followed. [`validated`] validates a body against it: where it is refused, it is `malformed` with the first keyword that it does not meet, in the validator's order and words (types §2.5): `at`, `expected` and `found`, as a violation says them, and never the value. [`value_past_its_bound`] holds to a value's bound a value that a member of the body carries, which a schema cannot state (bounds §1), for a call that asks it between the two steps. [`read_as`] reads a body that its definition passed by the call's type. A definition that the validator does not read, and a body that its definition passes and its type does not read, are faults of the program's own: each is `internal_error`, said at `error` with the call's name alone.

use found::Found;
use graphs::{VALUE_DEEPEST, VALUE_MOST_BYTES, ValueBound};
use output::{MalformedDetails, MalformedFound, Refusal};
use pointer::Pointer;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use validator::Validator;

/// Returns the validator of the definition named `name` under the `$defs` of `schema`, read within the whole schema; none where the validator does not read it.
///
/// # Examples
///
/// ```
/// use kinegraph_requests::definition;
/// use serde_json::json;
///
/// let schema = json!({"$defs": {"Ask": {"type": "object", "required": ["run"]}}});
/// assert!(definition(&schema, "Ask").is_some());
/// assert!(definition(&schema, "Tell").is_none());
/// ```
#[must_use]
pub fn definition(schema: &Value, name: &str) -> Option<Validator> {
    let at = Pointer::root().key("$defs").key(name);
    Validator::new(schema).ok()?.at(&at)
}

/// Returns `body` of the call `call` as one JSON value, where `definition`, the validator of its call's body, passes it.
///
/// # Errors
///
/// [`Refusal::Malformed`] where `definition` refuses it, with the first keyword that it does not meet in the validator's order: where, what was expected there, and the kind of value found; [`Refusal::InternalError`] where there is no `definition`, since the validator did not read the call's schema.
///
/// # Examples
///
/// ```
/// use output::Refusal;
/// use kinegraph_requests::{definition, validated};
/// use serde_json::json;
///
/// let schema = json!({"$defs": {"Ask": {"type": "object", "properties": {"run": {"type": "string"}}}}});
/// let ask = definition(&schema, "Ask");
/// let body = json!({"run": 7});
/// let Err(Refusal::Malformed(details)) = validated(ask.as_ref(), "ask", body.as_object().unwrap()) else {
///     panic!("a run that is a number is not taken");
/// };
/// assert_eq!(details.at.as_str(), "/run");
/// assert_eq!(details.expected, "text");
/// ```
pub fn validated(
    definition: Option<&Validator>,
    call: &str,
    body: &Map<String, Value>,
) -> Result<Value, Refusal> {
    let Some(definition) = definition else {
        log::error!("the published schema of the body of `{call}` is not read by the validator");
        return Err(Refusal::InternalError);
    };
    let value = Value::Object(body.clone());
    if let Some(unmet) = definition.unmet(&value).first() {
        return Err(Refusal::Malformed(MalformedDetails {
            at: unmet.at.clone(),
            expected: unmet.expectation(),
            found: MalformedFound::Kind(unmet.found),
        }));
    }
    Ok(value)
}

/// Returns, where the value of `body`'s member `member` is past a value's bound (bounds §1), the details by which the body is `malformed`: that member, what was expected there, and the kind of value found; none where the value is within the bound, or the body has no such member. A schema cannot state the bound, so a call whose body holds such a value asks it between [`validated`] and [`read_as`].
///
/// How deep the value nests is judged first, and then how many bytes its canonical form takes, as the engine judges a value, in the same words ([`ValueBound::expected`]). A body that the judge admitted nests within [`nesting::DEEPEST`], so the value's form can be written. A value with no canonical form, which holds a number that no finite double holds, has no size within the bound.
///
/// # Examples
///
/// ```
/// use kinegraph_requests::value_past_its_bound;
/// use serde_json::json;
///
/// let within = json!({"note": "a".repeat(1_048_574)});
/// assert!(value_past_its_bound(within.as_object().unwrap(), "note").is_none());
/// let past = json!({"note": "a".repeat(1_048_575)});
/// let details = value_past_its_bound(past.as_object().unwrap(), "note");
/// assert_eq!(details.map(|details| details.at.to_string()), Some("/note".to_owned()));
/// ```
#[must_use]
pub fn value_past_its_bound(body: &Map<String, Value>, member: &str) -> Option<MalformedDetails> {
    let value = body.get(member)?;
    let form = canonical::canonical(value).ok();
    let past = match &form {
        Some(form) if nesting::past(form, VALUE_DEEPEST).is_some() => ValueBound::Depth,
        Some(form) if form.len() <= VALUE_MOST_BYTES => return None,
        Some(_) | None => ValueBound::Size,
    };
    Some(MalformedDetails {
        at: Pointer::root().key(member),
        expected: past.expected(),
        found: MalformedFound::Kind(Found::of(value)),
    })
}

/// Returns what `body` of the call `call`, which its definition passed ([`validated`]), holds, read by the call's type `T`.
///
/// # Errors
///
/// [`Refusal::InternalError`] where `T` does not read it: the definition and the type state the body apart, which is the program's fault.
pub fn read_as<T: DeserializeOwned>(call: &str, body: Value) -> Result<T, Refusal> {
    serde_json::from_value(body).map_err(|_| {
        log::error!("a body of `{call}` that its schema passes is not read by its type");
        Refusal::InternalError
    })
}
