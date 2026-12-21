// SPDX-License-Identifier: Apache-2.0
//! How a kind's work is tried in attempts: the forms of `retry` and `timeout_seconds`, which a
//! node and its kind's manifest write alike (document §2, manifest §1).

use pointer::Pointer;
use serde_json::{Map, Value};

use crate::findings::{Findings, Object};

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
const EXHAUSTED: [(&str, ()); 2] = [("fail", ()), ("hold", ())];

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
    let retry = findings.object(at, retry, Object::Retry, &RETRY)?;
    let forms: [(&str, Fits, &str); 4] = [
        (
            "attempts",
            |value| whole(value, 1.0, f64::INFINITY),
            "a whole number of 1 or more",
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
    findings.one_of(at, retry, "exhausted", &EXHAUSTED);
    Some(retry)
}

/// Judges `timeout_seconds`, at `at`: a whole number of seconds of 1 or more (document §2).
pub(crate) fn timeout(findings: &mut Findings, at: &Pointer, timeout: &Value) {
    if !whole(timeout, 1.0, f64::INFINITY) {
        let message = "\"timeout_seconds\" is a whole number of seconds of 1 or more, and this value \
                       is not one.";
        findings.add(at.clone(), message.to_owned());
    }
}

/// Returns whether `value` is a whole number from `least` to `most`, compared as a double.
fn whole(value: &Value, least: f64, most: f64) -> bool {
    value
        .as_f64()
        .is_some_and(|number| number.fract() == 0.0 && (least..=most).contains(&number))
}

/// Returns whether `value` is a number of `least` or more, compared as a double.
fn at_least(value: &Value, least: f64) -> bool {
    value.as_f64().is_some_and(|number| number >= least)
}
