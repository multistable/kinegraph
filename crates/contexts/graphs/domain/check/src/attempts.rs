// SPDX-License-Identifier: Apache-2.0
//! How a kind's work is tried in attempts: the forms of `retry` and `timeout_seconds`, which a
//! node and its kind's manifest write alike (document §2, manifest §1), and each resolved once,
//! from the node, else the manifest, else document §2.

use std::num::NonZeroU32;

use graphs::Exhausted;
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::findings::{Findings, Object};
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

/// What follows a node's last failed attempt, by name (document §2).
const EXHAUSTED: [(&str, Exhausted); 2] = [("fail", Exhausted::Fail), ("hold", Exhausted::Hold)];

/// The most attempts, and the longest attempt in seconds: the most that the format's count of
/// 32 bits holds.
const MOST_COUNT: f64 = 4_294_967_295.0;

/// The longest that a held firing waits for a person, in seconds (document §2).
const LONGEST_HOLD: f64 = 2_592_000.0;

/// Returns whether a value is of a field's form.
type Fits = fn(&Value) -> bool;

/// Judges what `retry` holds, at `at`: any of its six fields, and each of five of them of its
/// form (document §2). Returns it where it is an object, so that its caller judges
/// `non_retryable_error_types`, which a node and a manifest are held to apart.
pub(crate) fn retry<'v>(
    findings: &mut Findings,
    at: &Pointer,
    retry: &'v Value,
) -> Option<&'v Map<String, Value>> {
    let retry = findings.object(at, retry, Object::Retry, &RETRY).ok()?;
    let forms: [(&str, Fits, &str); 4] = [
        (
            "attempts",
            |value| whole(value, 1.0, MOST_COUNT),
            "a whole number from 1 to 4,294,967,295",
        ),
        (
            "first_seconds",
            |value| at_least(value, 0.0),
            "a number of 0 or more",
        ),
        (
            "factor",
            |value| at_least(value, 1.0),
            "a number of 1 or more",
        ),
        (
            "hold_seconds",
            |value| whole(value, 60.0, LONGEST_HOLD),
            "a whole number of seconds from 60 to 2,592,000",
        ),
    ];
    for (field, fits, form) in forms {
        if retry.get(field).is_some_and(|value| !fits(value)) {
            let quoted = Value::from(field);
            let message = format!("{quoted} is {form}, and this value is not one.");
            findings.add(at.key(field), message);
        }
    }
    findings.one_of(at, retry, "exhausted", &EXHAUSTED).ok();
    Some(retry)
}

/// Judges `timeout_seconds`, at `at`: a whole number of seconds of 1 or more (document §2),
/// which the format's count holds.
pub(crate) fn timeout(findings: &mut Findings, at: &Pointer, timeout: &Value) {
    if !whole(timeout, 1.0, MOST_COUNT) {
        let message = "\"timeout_seconds\" is a whole number of seconds from 1 to 4,294,967,295, \
                       and this value is not one.";
        findings.add(at.clone(), message.to_owned());
    }
}

/// Returns whether `value` is a whole number from `least` to `most`, compared as a double.
pub(crate) fn whole(value: &Value, least: f64, most: f64) -> bool {
    value
        .as_f64()
        .is_some_and(|number| number.fract() == 0.0 && (least..=most).contains(&number))
}

/// Returns whether `value` is a number of `least` or more, compared as a double.
fn at_least(value: &Value, least: f64) -> bool {
    value.as_f64().is_some_and(|number| number >= least)
}

/// Returns `retry`, resolved once: each of its fields but `non_retryable_error_types`, which the
/// check refuses where stated, as the node's `retry` states it, else as the manifest's `retry`
/// states it, else as document §2 gives it. None where a field that one states is not of its
/// form, which the check has refused.
pub(crate) fn resolved(node: Option<&Value>, manifest: Option<&Value>) -> Option<Retry> {
    let stated = [node, manifest].map(|retry| retry.and_then(Value::as_object));
    let exhausted = |value: &Value| {
        let name = value.as_str()?;
        EXHAUSTED
            .iter()
            .find(|(named, _)| *named == name)
            .map(|(_, it)| *it)
    };
    Some(Retry {
        attempts: field(
            stated,
            "attempts",
            positive,
            NonZeroU32::MIN.saturating_add(2),
        )?,
        first_seconds: field(stated, "first_seconds", Value::as_f64, 1.0)?,
        factor: field(stated, "factor", Value::as_f64, 2.0)?,
        exhausted: field(stated, "exhausted", exhausted, Exhausted::Fail)?,
        hold_seconds: field(stated, "hold_seconds", count, 259_200)?,
    })
}

/// Returns `timeout_seconds`, resolved once: as the node states it, else as the manifest
/// states it, else 60 (document §2). None where the one that holds is not a count of 1 or more.
pub(crate) fn timeout_resolved(
    node: Option<&Value>,
    manifest: Option<&Value>,
) -> Option<NonZeroU32> {
    node.or(manifest)
        .map_or(Some(NonZeroU32::MIN.saturating_add(59)), positive)
}

/// Returns the field `name` of the first of `stated` that states it, read by `read`; `left_out`
/// where neither does, and none where it is not of its form.
fn field<T>(
    stated: [Option<&Map<String, Value>>; 2],
    name: &str,
    read: impl Fn(&Value) -> Option<T>,
    left_out: T,
) -> Option<T> {
    match stated
        .into_iter()
        .flatten()
        .find_map(|retry| retry.get(name))
    {
        Some(value) => read(value),
        None => Some(left_out),
    }
}

/// Returns `value` as a count: a whole number from 0 to the most that 32 bits hold, read as
/// [`whole`] reads it, so that a count that the check took is read.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a whole number from 0 to the most that 32 bits hold is a u32 exactly"
)]
fn count(value: &Value) -> Option<u32> {
    whole(value, 0.0, MOST_COUNT).then(|| value.as_f64().map(|count| count as u32))?
}

/// Returns `value` as a count of 1 or more, which the check proves of `attempts` and
/// `timeout_seconds`.
fn positive(value: &Value) -> Option<NonZeroU32> {
    count(value).and_then(NonZeroU32::new)
}
