// SPDX-License-Identifier: Apache-2.0
//! An instant, read from the one form that it writes, and refused where a text is not written so or names no instant.

use kinegraph_runs::{Instant, NotAnInstant};
use serde_json::json;

use crate::instant_texts::{ADMITTED, REFUSED_FOR_CALENDAR, REFUSED_FOR_FORM};

/// An instant that is read writes the text that it was read from, as text and as JSON.
///
/// Scenario: each text of `ADMITTED` in `instant_texts.rs` is read: a whole second, fractions of 1, 2 and 9 digits, a leap day, and the first and the last instants that the form can write.
///
/// Expected behavior:
/// - each is read, and writes its text again, as text and as a JSON string.
#[test]
fn an_instant_writes_the_text_that_it_was_read_from() {
    for text in ADMITTED {
        let at = text.parse::<Instant>();
        assert_eq!(at.map(|at| at.to_string()), Ok(text.to_owned()));
        let read = serde_json::from_value::<Instant>(json!(text)).map(|at| json!(at));
        assert_eq!(read.ok(), Some(json!(text)), "{text}");
    }
}

/// Two instants order as the times that they name do, and not as their texts do.
///
/// Scenario: six instants are read, out of order, and sorted: the first of the year 0, a leap
/// day, a whole second, the same second and a half, whose text comes before the whole second's
/// since `.` comes before `Z`, the next second, and the last instant of 9999.
///
/// Expected behavior:
/// - each of the six is read;
/// - they come in the order of time: the year 0, the leap day, the whole second, the half, the
///   next second, and the last instant of 9999.
#[test]
fn instants_order_as_time_does() {
    let read = |texts: &[&str]| -> Vec<Option<Instant>> {
        texts.iter().map(|text| text.parse().ok()).collect()
    };
    let mut sorted = read(&[
        "9999-12-31T23:59:59.999999999Z",
        "2026-12-21T09:30:00.5Z",
        "2026-12-21T09:30:01Z",
        "2024-02-29T12:00:00Z",
        "2026-12-21T09:30:00Z",
        "0000-01-01T00:00:00Z",
    ]);
    sorted.sort();
    let in_time = read(&[
        "0000-01-01T00:00:00Z",
        "2024-02-29T12:00:00Z",
        "2026-12-21T09:30:00Z",
        "2026-12-21T09:30:00.5Z",
        "2026-12-21T09:30:01Z",
        "9999-12-31T23:59:59.999999999Z",
    ]);
    assert!(in_time.iter().all(Option::is_some));
    assert_eq!(sorted, in_time);
}

/// A text that is not written in an instant's one form is refused for its form.
///
/// Scenario: each text of `REFUSED_FOR_FORM` in `instant_texts.rs` is read: among them an offset in place of `Z`, a lower-case `z`, a fraction of 10 digits, a fraction whose last digit is `0`, and an instant with a closing line feed.
///
/// Expected behavior:
/// - each is refused with `Form`, as text, and refused as JSON.
#[test]
fn a_text_not_written_as_an_instant_is_refused_for_its_form() {
    for text in REFUSED_FOR_FORM {
        assert_eq!(text.parse::<Instant>(), Err(NotAnInstant::Form), "{text}");
        assert!(
            serde_json::from_value::<Instant>(json!(text)).is_err(),
            "{text}"
        );
    }
}

/// A text in an instant's form that names no instant is refused for the calendar.
///
/// Scenario: each text of `REFUSED_FOR_CALENDAR` in `instant_texts.rs` is read: the 30th of February, the 29th of February of 2026, month 13, hour 24, minute 60, and the leap second `23:59:60`.
///
/// Expected behavior:
/// - each is refused with `Calendar`, as text, and refused as JSON.
#[test]
fn a_text_that_names_no_instant_is_refused_for_the_calendar() {
    for text in REFUSED_FOR_CALENDAR {
        assert_eq!(
            text.parse::<Instant>(),
            Err(NotAnInstant::Calendar),
            "{text}"
        );
        assert!(
            serde_json::from_value::<Instant>(json!(text)).is_err(),
            "{text}"
        );
    }
}

/// The schema states an instant's one form by its pattern, which is the form that the reader reads, and names it `Instant`.
///
/// Scenario: the schema of an instant is generated.
///
/// Expected behavior:
/// - it is a string named `Instant`;
/// - its pattern is the date, `T`, the time of day to the second, a fraction of 1 to 9 digits whose last is not `0` where there is one, and `Z`, the whole text.
#[test]
fn the_schema_states_an_instant_s_form_by_its_pattern() {
    let schema = serde_json::to_value(schemars::schema_for!(Instant)).ok();
    let stated = schema.as_ref().map(|schema| {
        (
            schema.get("title"),
            schema.get("type"),
            schema.get("pattern"),
        )
    });
    assert_eq!(
        stated,
        Some((
            Some(&json!("Instant")),
            Some(&json!("string")),
            Some(&json!(
                r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]{0,8}[1-9])?Z$"
            ))
        ))
    );
}
