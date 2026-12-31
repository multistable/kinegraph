// SPDX-License-Identifier: Apache-2.0
//! How a kind's work is tried in attempts: the forms of `retry` and `timeout_seconds`, which a
//! node and its kind's manifest write alike (document §2, manifest §1), and each resolved once,
//! from the node, else the manifest, else document §2.

use std::num::NonZeroU32;

use graphs::bounds::{
    ATTEMPTS_LEFT_OUT, FACTOR_LEFT_OUT, FIRST_SECONDS_LEFT_OUT, HOLD_SECONDS_LEFT_OUT,
    LEAST_FACTOR, LEAST_FIRST_SECONDS, LEAST_HOLD_SECONDS, MOST_HOLD_SECONDS,
    TIMEOUT_SECONDS_LEFT_OUT,
};
use graphs::{Exhausted, Rule};
use number::{MOST_AGREED, MOST_AGREED_DOUBLE, WholeNumber, whole_number};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::findings::{Findings, Object, Refused};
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
    let first_seconds = format!(
        "a number from {LEAST_FIRST_SECONDS} to {}",
        grouped(MOST_AGREED)
    );
    let factor = format!("a number from {LEAST_FACTOR} to {}", grouped(MOST_AGREED));
    let forms: [(&str, Fits, &str, Refusing); 4] = [
        (
            "attempts",
            |value| whole(value, 1, u32::MAX).is_some(),
            attempts.as_str(),
            whole_refused,
        ),
        (
            "first_seconds",
            |value| within(value, LEAST_FIRST_SECONDS),
            first_seconds.as_str(),
            number_refused,
        ),
        (
            "factor",
            |value| within(value, LEAST_FACTOR),
            factor.as_str(),
            number_refused,
        ),
        (
            "hold_seconds",
            |value| whole(value, LEAST_HOLD_SECONDS, MOST_HOLD_SECONDS).is_some(),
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
    if whole(timeout, 1, u32::MAX).is_none() {
        let message = format!(
            "\"timeout_seconds\" is a whole number of seconds from 1 to {}, and this value is not \
             one.",
            grouped(u32::MAX)
        );
        findings.add(at.clone(), whole_refused(timeout), message);
    }
}

/// Returns `value` as a whole number from `least` to `most`, read as [`whole_number`] reads it
/// (types §2.6); none where it is not one.
pub(crate) fn whole(value: &Value, least: u32, most: u32) -> Option<u32> {
    match value.as_number().and_then(whole_number)? {
        WholeNumber::Unsigned(whole) => u32::try_from(whole)
            .ok()
            .filter(|whole| (least..=most).contains(whole)),
        WholeNumber::Signed(_) => None,
    }
}

/// Returns the rule of `value`, which a field of whole numbers within bounds refuses: out of its
/// bounds where it is a number of no fraction, an integer (types §2.6), and of another form
/// where it is anything else. It tests the fraction itself, since [`whole_number`] gives none
/// past 64 bits, where a number of no fraction is still an integer, and so outside its bounds.
pub(crate) fn whole_refused(value: &Value) -> Rule {
    let whole = value.as_f64().is_some_and(|number| number.fract() == 0.0);
    if whole {
        Rule::OutOfBounds
    } else {
        Rule::WrongForm
    }
}

/// Returns the rule of `value`, which a field of numbers from a least to a most refuses:
/// [`Rule::OutOfBounds`] where it is a number, and of another form where it is none.
fn number_refused(value: &Value) -> Rule {
    if value.is_number() {
        Rule::OutOfBounds
    } else {
        Rule::WrongForm
    }
}

/// Returns whether `value` is a number from `least` to the most of a published number not held in
/// 32 bits, [`MOST_AGREED_DOUBLE`] (types §2.6), compared as a double.
fn within(value: &Value, least: f64) -> bool {
    value
        .as_f64()
        .is_some_and(|number| (least..=MOST_AGREED_DOUBLE).contains(&number))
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
            |value| whole(value, 0, u32::MAX),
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

/// Returns `cap`, at `at`, the most emissions of a port or the most messages of a receive: a whole
/// number of 1 or more (manifest §3, kinds §5), which a count of 32 bits holds, so at most
/// `u32::MAX`; refused, with a finding, where it is none.
pub(crate) fn cap(
    findings: &mut Findings,
    at: &Pointer,
    cap: &Value,
) -> Result<NonZeroU32, Refused> {
    positive(cap).ok_or_else(|| {
        let message = format!(
            "\"cap\" is a whole number from 1 to {}, and this value is not one.",
            grouped(u32::MAX)
        );
        findings.add(at.clone(), whole_refused(cap), message)
    })
}

/// Returns `value` as a count of 1 or more, which the check proves of `attempts`, of
/// `timeout_seconds` and of a `cap`.
pub(crate) fn positive(value: &Value) -> Option<NonZeroU32> {
    whole(value, 1, u32::MAX).and_then(NonZeroU32::new)
}
