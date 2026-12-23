// SPDX-License-Identifier: Apache-2.0
//! How a kind's work is tried in attempts: the forms of `retry` and `timeout_seconds`, which a
//! node and its kind's manifest write alike (document §2, manifest §1), and each resolved once,
//! from the node, else the manifest, else document §2.

use std::num::NonZeroU32;

use graphs::bounds::{
    ATTEMPTS_LEFT_OUT, FACTOR_LEFT_OUT, FIRST_SECONDS_LEFT_OUT, HOLD_SECONDS_LEFT_OUT,
    LEAST_HOLD_SECONDS, MOST_HOLD_SECONDS, TIMEOUT_SECONDS_LEFT_OUT,
};
use graphs::{Exhausted, Rule};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::findings::{Findings, Object};
use crate::forms::grouped;
use crate::graph::Retry;

/// The fields that `retry` takes (document §2).
const RETRY: [&str; 6] = [
    "attempts",
    "first_seconds",
    "factor",
    "non_retryable_error_types",
    "exhausted",
    "hold_seconds",
];

/// Returns whether a value is of a field's form.
type Fits = fn(&Value) -> bool;

/// Returns the rule of a value that a field refuses.
type Refusing = fn(&Value) -> Rule;

/// Judges what `retry` holds, at `at`: any of its six fields, and each of five of them of its
/// form (document §2). Returns it where it is an object, so that its caller judges
/// `non_retryable_error_types`, which a node and a manifest are held to apart.
pub(crate) fn retry<'v>(
    findings: &mut Findings,
    at: &Pointer,
    retry: &'v Value,
) -> Option<&'v Map<String, Value>> {
    let retry = findings.object(at, retry, Object::Retry, &RETRY).ok()?;
    let attempts = format!("a whole number from 1 to {}", grouped(u32::MAX));
    let hold = format!(
        "a whole number of seconds from {} to {}",
        grouped(LEAST_HOLD_SECONDS),
        grouped(MOST_HOLD_SECONDS)
    );
    let forms: [(&str, Fits, &str, Refusing); 4] = [
        (
            "attempts",
            |value| whole(value, 1.0, f64::from(u32::MAX)),
            attempts.as_str(),
            whole_refused,
        ),
        (
            "first_seconds",
            |value| at_least(value, 0.0),
            "a number of 0 or more",
            number_refused,
        ),
        (
            "factor",
            |value| at_least(value, 1.0),
            "a number of 1 or more",
            number_refused,
        ),
        (
            "hold_seconds",
            |value| {
                whole(
                    value,
                    f64::from(LEAST_HOLD_SECONDS),
                    f64::from(MOST_HOLD_SECONDS),
                )
            },
            hold.as_str(),
            whole_refused,
        ),
    ];
    for (field, fits, form, refusing) in forms {
        if let Some(value) = retry.get(field).filter(|value| !fits(value)) {
            let quoted = Value::from(field);
            let message = format!("{quoted} is {form}, and this value is not one.");
            findings.add(at.key(field), refusing(value), message);
        }
    }
    let exhausted = Exhausted::ALL.map(|exhausted| (exhausted.word(), exhausted));
    findings.one_of(at, retry, "exhausted", &exhausted).ok();
    Some(retry)
}

/// Judges `timeout_seconds`, at `at`: a whole number of seconds of 1 or more (document §2),
/// which the format's count of 32 bits holds, so at most `u32::MAX`.
pub(crate) fn timeout(findings: &mut Findings, at: &Pointer, timeout: &Value) {
    if !whole(timeout, 1.0, f64::from(u32::MAX)) {
        let message = format!(
            "\"timeout_seconds\" is a whole number of seconds from 1 to {}, and this value is not \
             one.",
            grouped(u32::MAX)
        );
        findings.add(at.clone(), whole_refused(timeout), message);
    }
}

/// Returns whether `value` is a whole number from `least` to `most`, compared as a double.
pub(crate) fn whole(value: &Value, least: f64, most: f64) -> bool {
    value
        .as_f64()
        .is_some_and(|number| number.fract() == 0.0 && (least..=most).contains(&number))
}

/// Returns the rule of `value`, which a field of whole numbers within bounds refuses: out of its
/// bounds where it is a whole number, and of another form where it is none.
pub(crate) fn whole_refused(value: &Value) -> Rule {
    let whole = value.as_f64().is_some_and(|number| number.fract() == 0.0);
    if whole {
        Rule::OutOfBounds
    } else {
        Rule::WrongForm
    }
}

/// Returns the rule of `value`, which a field of numbers from a least one refuses: out of its
/// bounds where it is a number, and of another form where it is none.
fn number_refused(value: &Value) -> Rule {
    if value.is_number() {
        Rule::OutOfBounds
    } else {
        Rule::WrongForm
    }
}

/// Returns whether `value` is a number of `least` or more, compared as a double.
fn at_least(value: &Value, least: f64) -> bool {
    value.as_f64().is_some_and(|number| number >= least)
}

/// Returns `retry`, resolved once: each of its fields but `non_retryable_error_types`, which the
/// check refuses where stated, as the node's `retry` states it, else as the manifest's `retry`
/// states it, else as document §2 gives it, by its name in the format. None where a field that
/// one states is not of its form, which the check has refused.
pub(crate) fn resolved(node: Option<&Value>, manifest: Option<&Value>) -> Option<Retry> {
    let stated = [node, manifest].map(|retry| retry.and_then(Value::as_object));
    let exhausted = |value: &Value| value.as_str().and_then(Exhausted::written);
    Some(Retry {
        attempts: field(
            stated,
            "attempts",
            positive,
            &Value::from(ATTEMPTS_LEFT_OUT),
        )?,
        first_seconds: field(
            stated,
            "first_seconds",
            Value::as_f64,
            &Value::from(FIRST_SECONDS_LEFT_OUT),
        )?,
        factor: field(
            stated,
            "factor",
            Value::as_f64,
            &Value::from(FACTOR_LEFT_OUT),
        )?,
        exhausted: field(
            stated,
            "exhausted",
            exhausted,
            &Value::from(Exhausted::LEFT_OUT.word()),
        )?,
        hold_seconds: field(
            stated,
            "hold_seconds",
            count,
            &Value::from(HOLD_SECONDS_LEFT_OUT),
        )?,
    })
}

/// Returns `timeout_seconds`, resolved once: as the node states it, else as the manifest
/// states it, else [`TIMEOUT_SECONDS_LEFT_OUT`] (document §2), each read as a count of 1 or
/// more. None where the one that holds is not one.
pub(crate) fn timeout_resolved(
    node: Option<&Value>,
    manifest: Option<&Value>,
) -> Option<NonZeroU32> {
    let left_out = Value::from(TIMEOUT_SECONDS_LEFT_OUT);
    positive(node.or(manifest).unwrap_or(&left_out))
}

/// Returns the field `name` of the first of `stated` that states it, else `left_out`, read by
/// `read`, so that a field left out is read as one stated is; none where it is not of its form.
fn field<T>(
    stated: [Option<&Map<String, Value>>; 2],
    name: &str,
    read: impl Fn(&Value) -> Option<T>,
    left_out: &Value,
) -> Option<T> {
    let value = stated
        .into_iter()
        .flatten()
        .find_map(|retry| retry.get(name));
    read(value.unwrap_or(left_out))
}

/// Returns `value` as a count: a whole number from 0 to the most that 32 bits hold, read as
/// [`whole`] reads it, so that a count that the check took is read.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a whole number from 0 to the most that 32 bits hold is a u32 exactly"
)]
fn count(value: &Value) -> Option<u32> {
    whole(value, 0.0, f64::from(u32::MAX)).then(|| value.as_f64().map(|count| count as u32))?
}

/// Returns `value` as a count of 1 or more, which the check proves of `attempts` and
/// `timeout_seconds`.
fn positive(value: &Value) -> Option<NonZeroU32> {
    count(value).and_then(NonZeroU32::new)
}
