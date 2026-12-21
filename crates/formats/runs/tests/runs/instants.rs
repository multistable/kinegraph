// SPDX-License-Identifier: Apache-2.0
//! An instant, read from the one form that it writes, and refused where a text is not written so or names no instant.

use kinegraph_runs::{Instant, NotAnInstant};
use serde_json::json;

/// An instant that is read writes the text that it was read from, as text and as JSON.
///
/// Scenario: a whole second, fractions of 1, 2 and 9 digits, the 29th of February of 2024, a leap year, the first instant of the year 0 and the last of the year 9999 are read.
///
/// Expected behavior:
/// - each is read, and writes its text again, as text and as a JSON string.
#[test]
fn an_instant_writes_the_text_that_it_was_read_from() {
    for text in [
        "2026-12-21T09:30:00Z",
        "2026-12-21T09:30:00.5Z",
        "2026-12-21T09:30:00.25Z",
        "2026-12-21T09:30:00.123456789Z",
        "2024-02-29T12:00:00Z",
        "0000-01-01T00:00:00Z",
        "9999-12-31T23:59:59.999999999Z",
    ] {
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
/// Scenario: an offset in place of `Z`, a space or a `t` in place of `T`, a lower-case `z`, no zone, no seconds, a week's date, a day with a space in place of its first digit, a fraction of 10 digits, a fraction whose last digit is `0`, a point with no digit, a comma in place of the point, a `Z` inside the fraction, and a year of 5 digits.
///
/// Expected behavior:
/// - each is refused with `Form`, as text, and refused as JSON.
#[test]
fn a_text_not_written_as_an_instant_is_refused_for_its_form() {
    for text in [
        "2026-12-21T09:30:00+00:00",
        "2026-12-21 09:30:00Z",
        "2026-12-21t09:30:00Z",
        "2026-12-21T09:30:00z",
        "2026-12-21T09:30:00",
        "2026-12-21T09:30Z",
        "2026-W51-1T09:30:00Z",
        "2026-12- 1T09:30:00Z",
        "2026-12-21T09:30:00.1234567891Z",
        "2026-12-21T09:30:00.50Z",
        "2026-12-21T09:30:00.Z",
        "2026-12-21T09:30:00,5Z",
        "2026-12-21T09:30:00.5ZZ",
        "12026-12-21T09:30:00Z",
    ] {
        assert_eq!(text.parse::<Instant>(), Err(NotAnInstant::Form), "{text}");
        assert!(
            serde_json::from_value::<Instant>(json!(text)).is_err(),
            "{text}"
        );
    }
}

/// A text in an instant's form that names no instant is refused for the calendar.
///
/// Scenario: the 30th of February, the 29th of February of 2026, month 13, hour 24, minute 60, and the leap second `23:59:60`.
///
/// Expected behavior:
/// - each is refused with `Calendar`, as text, and refused as JSON.
#[test]
fn a_text_that_names_no_instant_is_refused_for_the_calendar() {
    for text in [
        "2026-02-30T09:30:00Z",
        "2026-02-29T09:30:00Z",
        "2026-13-01T09:30:00Z",
        "2026-12-21T24:00:00Z",
        "2026-12-21T09:60:00Z",
        "2026-12-31T23:59:60Z",
    ] {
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
