// SPDX-License-Identifier: Apache-2.0
//! What an expression gives when it is evaluated: a transform, applied or not, and a date and a time read as UTC whatever the zone of the machine.

use std::env;
use std::process::Command;

use kinegraph_jsonata::{Expression, Failure};
use serde_json::{Value, json};

use crate::BOUNDS;

/// The check that reads a date and a time with no offset, which runs again under other zones.
const IN_UTC: &str = "evaluation::a_date_and_a_time_with_no_offset_are_read_in_utc";

/// Returns what `text` gives over `data`.
fn evaluated(text: &str, data: &Value) -> Result<Option<Value>, Failure> {
    Expression::parse(text, BOUNDS).unwrap().evaluate(data)
}

/// A transform that is not applied is a function, which no value of JSON is, so an expression that gives one fails.
///
/// Scenario: `|lines|{"checked": true}|` alone, evaluated over an object.
///
/// Expected behavior:
/// - the evaluation fails as one that gives a function.
#[test]
fn a_transform_that_is_not_applied_fails_as_a_function() {
    let data = json!({"order": {"lines": {"sku": "a"}}});

    assert_eq!(
        evaluated("|lines|{\"checked\": true}|", &data),
        Err(Failure::Function)
    );
}

/// A transform applied with `~>` gives a copy of what it is applied to, changed where its location reads, and leaves the value that it read as it was.
///
/// Scenario: `order ~> |lines|{"checked": true}|` over an order with one line, then `order` alone.
///
/// Expected behavior:
/// - the first gives the order with `checked` added to its line;
/// - the second gives the order as it was.
#[test]
fn a_transform_applied_with_the_chain_operator_gives_the_changed_value() {
    let data = json!({"order": {"lines": {"sku": "a"}, "total": 3}});

    assert_eq!(
        evaluated("order ~> |lines|{\"checked\": true}|", &data),
        Ok(Some(
            json!({"lines": {"sku": "a", "checked": true}, "total": 3})
        ))
    );
    assert_eq!(
        evaluated("order", &data),
        Ok(Some(json!({"lines": {"sku": "a"}, "total": 3})))
    );
}

/// `$toMillis` reads a date and a time that state no offset as UTC.
///
/// Scenario: `$toMillis("2024-01-01T10:00:00")`, in the zone that the check runs under.
///
/// Expected behavior:
/// - it gives 1704103200000, ten o'clock on the first of January 2024 in UTC.
#[test]
fn a_date_and_a_time_with_no_offset_are_read_in_utc() {
    assert_eq!(
        evaluated("$toMillis(\"2024-01-01T10:00:00\")", &json!({})),
        Ok(Some(json!(1_704_103_200_000_i64)))
    );
}

/// What the machine's zone is changes nothing of what `$toMillis` reads: the check above passes under a zone behind UTC and under one ahead of it.
///
/// Scenario: this program of checks, run again with that check alone, under `TZ=America/New_York` and under `TZ=Asia/Tokyo`.
///
/// Expected behavior:
/// - each run succeeds, and says that one check passed.
#[test]
fn a_date_and_a_time_are_read_alike_in_each_zone() {
    let program = env::current_exe().unwrap();

    for zone in ["America/New_York", "Asia/Tokyo"] {
        let run = Command::new(&program)
            .args(["--exact", IN_UTC])
            .env("TZ", zone)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&run.stdout);

        assert!(run.status.success(), "{zone}: {said}");
        assert!(said.contains("1 passed"), "{zone}: {said}");
    }
}
