// SPDX-License-Identifier: Apache-2.0
//! An instant, made from the system's time, read from the one form that it writes, and refused where a text is not written so or names no instant; and an instant that the engine did not write, read from its three forms and written in the engine's one.

use std::time::{Duration, UNIX_EPOCH};

use kinegraph_graphs::{GivenInstant, Instant, NotAnInstant, duration_of};
use serde_json::json;

use crate::instant_texts::{
    ADMITTED, GIVEN, GIVEN_REFUSED_FOR_CALENDAR, GIVEN_REFUSED_FOR_FORM, REFUSED_FOR_CALENDAR,
    REFUSED_FOR_FORM,
};

/// An instant made from the system's time names that time to the nanosecond, and the first or the last instant that the form writes where the time is past either.
///
/// Scenario: an instant is made from the system's time at the Unix epoch, 1,797,931,800.25 seconds after it, 1.000000001 seconds before it, and 2^40 seconds before and after it, which are past the year 0 and the year 9999.
///
/// Expected behavior:
/// - they write `1970-01-01T00:00:00Z`, `2026-12-22T09:30:00.25Z` and `1969-12-31T23:59:58.999999999Z`;
/// - the two past the form write `0000-01-01T00:00:00Z` and `9999-12-31T23:59:59.999999999Z`.
#[test]
fn an_instant_made_from_the_system_s_time_names_it_to_the_nanosecond() {
    let far = Duration::from_secs(1 << 40);
    let times = [
        UNIX_EPOCH,
        UNIX_EPOCH + Duration::from_millis(1_797_931_800_250),
        UNIX_EPOCH - Duration::new(1, 1),
        UNIX_EPOCH.checked_sub(far).unwrap(),
        UNIX_EPOCH.checked_add(far).unwrap(),
    ];

    let written = times.map(|time| Instant::of(time).to_string());

    assert_eq!(
        written,
        [
            "1970-01-01T00:00:00Z",
            "2026-12-22T09:30:00.25Z",
            "1969-12-31T23:59:58.999999999Z",
            "0000-01-01T00:00:00Z",
            "9999-12-31T23:59:59.999999999Z",
        ]
    );
}

/// An instant that is read writes the text that it was read from, as text and as JSON.
///
/// Scenario: each text of `ADMITTED` in `instants/texts.rs` is read: a whole second, fractions of 1, 2 and 9 digits, a leap day, and the first and the last instants that the form can write.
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
/// Scenario: each text of `REFUSED_FOR_FORM` in `instants/texts.rs` is read: among them an offset in place of `Z`, a lower-case `z`, a fraction of 10 digits, a fraction whose last digit is `0`, and an instant with a closing line feed.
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
/// Scenario: each text of `REFUSED_FOR_CALENDAR` in `instants/texts.rs` is read: the 30th of February, the 29th of February of 2026, month 13, hour 24, minute 60, second 60 at `09:30`, and the leap second `23:59:60`.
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

/// An instant some seconds later is that instant, to the nanosecond, and the seconds between two instants are an integer where they are whole and a number with a fraction where they are not.
///
/// Scenario: a day, 30 days and a nanosecond after an instant with a fraction; the seconds from that instant to a day later, to half a second later, and back; from 2026-01-01T00:00:00Z to 2026-01-01T00:00:01.722559976Z; and from 2026-01-01T00:00:00Z to 2026-09-01T00:00:00.000000001Z and to 2026-09-01T00:00:00.999999999Z, 243 days and a nanosecond, and 243 days and a second less a nanosecond, later, and back from the second.
///
/// Expected behavior:
/// - a day later is the same time of day the next day, with its fraction, 30 days later crosses the year, and a nanosecond later adds the ninth digit;
/// - the seconds to a day later are the integer `86400`, to half a second later `0.5`, and back `-0.5`;
/// - the seconds to 1.722559976 s later are the nearest double to them, written `1.722559976`;
/// - those over 243 days and a nanosecond are the integer `20995200`, those to a nanosecond less than a second after that are the integer `20995201`, and back `-20995201`, since the nearest double to each has no fraction.
#[test]
fn an_instant_moves_by_seconds_and_measures_the_seconds_between_two() {
    let at: Instant = "2026-12-21T09:30:00.25Z".parse().unwrap();
    let day = at.later_by(Duration::from_hours(24));
    assert_eq!(day.to_string(), "2026-12-22T09:30:00.25Z");
    assert_eq!(
        at.later_by(Duration::from_hours(720)).to_string(),
        "2027-01-20T09:30:00.25Z"
    );
    assert_eq!(
        at.later_by(Duration::from_nanos(1)).to_string(),
        "2026-12-21T09:30:00.250000001Z"
    );
    assert_eq!(day.seconds_since(at), serde_json::Number::from(86_400));
    assert!(day.seconds_since(at).is_i64());
    let half: Instant = "2026-12-21T09:30:00.75Z".parse().unwrap();
    assert_eq!(half.seconds_since(at).as_f64(), Some(0.5));
    assert_eq!(at.seconds_since(half).as_f64(), Some(-0.5));
    let start: Instant = "2026-01-01T00:00:00Z".parse().unwrap();
    let later: Instant = "2026-09-01T00:00:00.000000001Z".parse().unwrap();
    assert_eq!(
        later.seconds_since(start),
        serde_json::Number::from(20_995_200)
    );
    assert!(later.seconds_since(start).is_i64());
    let soon: Instant = "2026-01-01T00:00:01.722559976Z".parse().unwrap();
    assert_eq!(soon.seconds_since(start).to_string(), "1.722559976");
    let almost: Instant = "2026-09-01T00:00:00.999999999Z".parse().unwrap();
    assert_eq!(
        almost.seconds_since(start),
        serde_json::Number::from(20_995_201)
    );
    assert_eq!(
        start.seconds_since(almost),
        serde_json::Number::from(-20_995_201)
    );
}

/// An instant moved past the last that can be written is the last that can be written: the move saturates at the end of the year 9999.
///
/// Scenario: 30 days after the first instant of 31 December 9999; one second after the last instant of the year 9999; the longest duration that Rust holds after the first instant of the year 0; and a day after the instant a day before that last.
///
/// Expected behavior:
/// - the first three give `9999-12-31T23:59:59.999999999Z`;
/// - the fourth reaches that last instant exactly, and gives it too.
#[test]
fn an_instant_moved_past_the_last_that_can_be_written_is_the_last() {
    let last = "9999-12-31T23:59:59.999999999Z";
    let start: Instant = "9999-12-31T00:00:00Z".parse().unwrap();
    assert_eq!(start.later_by(Duration::from_hours(720)).to_string(), last);
    let end: Instant = last.parse().unwrap();
    assert_eq!(end.later_by(Duration::from_secs(1)).to_string(), last);
    let first: Instant = "0000-01-01T00:00:00Z".parse().unwrap();
    assert_eq!(first.later_by(Duration::MAX).to_string(), last);
    let day_before: Instant = "9999-12-30T23:59:59.999999999Z".parse().unwrap();
    assert_eq!(day_before.later_by(Duration::from_hours(24)), end);
}

/// An instant counts the whole milliseconds since the Unix epoch, as a UUID of version 7 counts its time, and 0 before the epoch, which such a UUID cannot count.
///
/// Scenario: the epoch, `1970-01-01T00:00:00Z`; a millisecond and 999,999 nanoseconds after it; an instant of 2026; the last instant that can be written; a nanosecond before the epoch; and the first instant of the year 0.
///
/// Expected behavior:
/// - the epoch is 0, the next is 1, its part of a millisecond left out, and the instant of 2026 and the last are their whole milliseconds since the epoch;
/// - the two before the epoch are 0.
#[test]
fn an_instant_counts_its_whole_milliseconds_since_the_unix_epoch_and_0_before_it() {
    let milliseconds = [
        "1970-01-01T00:00:00Z",
        "1970-01-01T00:00:00.001999999Z",
        "2026-12-22T09:30:00.25Z",
        "9999-12-31T23:59:59.999999999Z",
        "1969-12-31T23:59:59.999999999Z",
        "0000-01-01T00:00:00Z",
    ]
    .map(|text| text.parse::<Instant>().unwrap().unix_milliseconds());

    assert_eq!(
        milliseconds,
        [0, 1, 1_797_931_800_250, 253_402_300_799_999, 0, 0]
    );
}

/// Seconds are taken as a duration to the nearest nanosecond, to the even one of two that are equally near, and more seconds than a duration holds are the longest duration, which from any instant reaches past the last (types §2.6).
///
/// Scenario: 1.5 seconds; 1/1024 and 3/1024 of a second, which are 976562.5 and 2929687.5 nanoseconds exactly; 0, -0 and the smallest double above 0; the largest double below 2^64; 2^64 seconds, 1e30 seconds and seconds without end, each more than a duration holds; and -1 second, the largest double below 0, the largest of those that are not subnormal, seconds without end below 0 and what is no number.
///
/// Expected behavior:
/// - 1.5 seconds are a second and a half, and each of the two ties goes to the even nanosecond, 976562 and 2929688;
/// - 0, -0 and the smallest double above 0, which is nearer to no nanosecond than to one, are no time at all;
/// - the largest double below 2^64 is its own whole number of seconds;
/// - each of the three that are more is the longest duration, and the first instant of the year 0 that much later is the last instant of the year 9999;
/// - each of the last five is no duration.
#[test]
fn seconds_are_a_duration_to_the_nearest_nanosecond_and_the_longest_where_they_are_more() {
    let last = "9999-12-31T23:59:59.999999999Z";
    let first: Instant = "0000-01-01T00:00:00Z".parse().unwrap();

    assert_eq!(duration_of(1.5), Some(Duration::from_millis(1_500)));
    assert_eq!(
        [duration_of(1.0 / 1024.0), duration_of(3.0 / 1024.0)],
        [
            Some(Duration::from_nanos(976_562)),
            Some(Duration::from_nanos(2_929_688))
        ]
    );
    assert_eq!(
        [0.0, -0.0, f64::from_bits(1)].map(duration_of),
        [Some(Duration::ZERO); 3]
    );
    assert_eq!(
        duration_of(18_446_744_073_709_549_568.0),
        Some(Duration::from_secs(18_446_744_073_709_549_568))
    );
    for more in [18_446_744_073_709_551_616.0, 1e30, f64::INFINITY] {
        let longest = duration_of(more);
        assert_eq!(longest, Some(Duration::MAX), "{more}");
        assert_eq!(
            longest.map(|by| first.later_by(by).to_string()).as_deref(),
            Some(last),
            "{more}"
        );
    }
    for none in [
        -1.0,
        -f64::from_bits(1),
        -f64::MIN_POSITIVE,
        f64::NEG_INFINITY,
        f64::NAN,
    ] {
        assert_eq!(duration_of(none), None, "{none}");
    }
}

/// A given instant is read from the engine's own text and from the two more ways that types §2.6 gives one that the engine did not write, and writes the engine's text of the instant that it names.
///
/// Scenario: each text of `GIVEN` in `instants/texts.rs` is read as a given instant, as text and as JSON: the engine's own texts, a fraction that ends in `0`, one of zeros alone, `+00:00` in place of `Z`, the two together, and the first and the last instants. Then each text of `ADMITTED` is read so too.
///
/// Expected behavior:
/// - each of `GIVEN` is read, and writes the engine's text beside it, as text and as a JSON string, and names the instant that the engine's text names;
/// - each of `ADMITTED` is read, and writes itself.
#[test]
fn a_given_instant_writes_the_engine_s_text_of_the_instant_that_it_names() {
    for (given, engine_s) in GIVEN {
        let at = given.parse::<GivenInstant>();
        assert_eq!(at.map(|at| at.to_string()), Ok(engine_s.to_owned()));
        assert_eq!(
            at.map(GivenInstant::instant),
            engine_s.parse::<Instant>(),
            "{given}"
        );
        let read = serde_json::from_value::<GivenInstant>(json!(given)).map(|at| json!(at));
        assert_eq!(read.ok(), Some(json!(engine_s)), "{given}");
    }
    for text in ADMITTED {
        let at = text.parse::<GivenInstant>();
        assert_eq!(at.map(|at| at.to_string()), Ok(text.to_owned()));
    }
}

/// A text that no form of a given instant writes is refused for its form, and one in such a form that names no instant for the calendar.
///
/// Scenario: each text of `GIVEN_REFUSED_FOR_FORM` in `instants/texts.rs` is read as a given instant: another offset, `-00:00`, a `t` and a `z` in lower case, fractions of 10 digits, both zones at once, an offset with no colon, no zone, and a closing line feed; then each of `GIVEN_REFUSED_FOR_CALENDAR`: a second of `60` under each zone, the 30th of February, hour 24, and minute 60.
///
/// Expected behavior:
/// - each of the first is refused with `Form`, as text, and refused as JSON;
/// - each of the second with `Calendar`, as text, and refused as JSON.
#[test]
fn a_given_text_that_is_no_instant_is_refused_for_its_form_or_for_the_calendar() {
    for text in GIVEN_REFUSED_FOR_FORM {
        assert_eq!(
            text.parse::<GivenInstant>(),
            Err(NotAnInstant::Form),
            "{text:?}"
        );
        assert!(
            serde_json::from_value::<GivenInstant>(json!(text)).is_err(),
            "{text:?}"
        );
    }
    for text in GIVEN_REFUSED_FOR_CALENDAR {
        assert_eq!(
            text.parse::<GivenInstant>(),
            Err(NotAnInstant::Calendar),
            "{text}"
        );
        assert!(
            serde_json::from_value::<GivenInstant>(json!(text)).is_err(),
            "{text}"
        );
    }
}

/// The schema states a given instant's forms by its pattern, which is the forms that its reader reads, and names it `GivenInstant`.
///
/// Scenario: the schema of a given instant is generated.
///
/// Expected behavior:
/// - it is a string named `GivenInstant`;
/// - its pattern is the date, `T`, the time of day to the second, a fraction of 1 to 9 digits where there is one, and `Z` or `+00:00`, the whole text.
#[test]
fn the_schema_states_a_given_instant_s_forms_by_its_pattern() {
    let schema = serde_json::to_value(schemars::schema_for!(GivenInstant)).ok();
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
            Some(&json!("GivenInstant")),
            Some(&json!("string")),
            Some(&json!(
                r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]{1,9})?(Z|\+00:00)$"
            ))
        ))
    );
}
