// SPDX-License-Identifier: Apache-2.0
//! The texts that are an instant, those refused for their form, and those refused for the calendar; and the same three of an instant that the engine did not write, which is given in more forms. The readers' tests and the schemas' read the same lists, so that the two answer alike where a pattern can answer.

/// Texts that are an instant: a whole second, fractions of 1, 2 and 9 digits, the 29th of February of 2024, a leap year, the first instant of the year 0 and the last of the year 9999.
pub(crate) const ADMITTED: [&str; 7] = [
    "2026-12-21T09:30:00Z",
    "2026-12-21T09:30:00.5Z",
    "2026-12-21T09:30:00.25Z",
    "2026-12-21T09:30:00.123456789Z",
    "2024-02-29T12:00:00Z",
    "0000-01-01T00:00:00Z",
    "9999-12-31T23:59:59.999999999Z",
];

/// Texts not written in an instant's one form: an offset in place of `Z`, a space or a `t` in place of `T`, a lower-case `z`, no zone, no seconds, a week's date, a day with a space in place of its first digit, a fraction of 10 digits, a fraction whose last digit is `0`, a point with no digit, a comma in place of the point, a `Z` inside the fraction, a year of 5 digits, and an instant with a closing line feed.
pub(crate) const REFUSED_FOR_FORM: [&str; 15] = [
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
    "2026-12-21T09:30:00Z\n",
];

/// Texts in an instant's form that name no instant: the 30th of February, the 29th of February of 2026, month 13, hour 24, minute 60, second 60 at `09:30`, and the leap second `23:59:60`.
pub(crate) const REFUSED_FOR_CALENDAR: [&str; 7] = [
    "2026-02-30T09:30:00Z",
    "2026-02-29T09:30:00Z",
    "2026-13-01T09:30:00Z",
    "2026-12-21T24:00:00Z",
    "2026-12-21T09:60:00Z",
    "2026-12-21T09:30:60Z",
    "2026-12-31T23:59:60Z",
];

/// Texts given as an instant that the engine did not write, each beside the engine's text of the instant that it names: the engine's own texts, a fraction that ends in `0`, a fraction of zeros alone, `+00:00` in place of `Z`, the two together, and the first and the last instants that the forms can write.
pub(crate) const GIVEN: [(&str, &str); 8] = [
    ("2026-12-21T09:30:00Z", "2026-12-21T09:30:00Z"),
    (
        "2026-12-21T09:30:00.123456789Z",
        "2026-12-21T09:30:00.123456789Z",
    ),
    ("2026-12-21T09:30:00.500Z", "2026-12-21T09:30:00.5Z"),
    ("2026-12-21T09:30:00.000Z", "2026-12-21T09:30:00Z"),
    ("2026-12-21T09:30:00+00:00", "2026-12-21T09:30:00Z"),
    ("2026-12-21T09:30:00.250+00:00", "2026-12-21T09:30:00.25Z"),
    ("0000-01-01T00:00:00.0Z", "0000-01-01T00:00:00Z"),
    (
        "9999-12-31T23:59:59.999999999+00:00",
        "9999-12-31T23:59:59.999999999Z",
    ),
];

/// Texts that no form of a given instant writes: another offset, `-00:00`, a `t` and a `z` in lower case, a fraction of 10 digits, one of 10 that ends in `0`, a point with no digit, both `+00:00` and `Z`, an offset with no colon, no zone, and a closing line feed after each of the two zones.
pub(crate) const GIVEN_REFUSED_FOR_FORM: [&str; 12] = [
    "2026-12-21T09:30:00+01:00",
    "2026-12-21T09:30:00-00:00",
    "2026-12-21t09:30:00Z",
    "2026-12-21T09:30:00z",
    "2026-12-21T09:30:00.1234567891Z",
    "2026-12-21T09:30:00.1234567890+00:00",
    "2026-12-21T09:30:00.+00:00",
    "2026-12-21T09:30:00+00:00Z",
    "2026-12-21T09:30:00+0000",
    "2026-12-21T09:30:00",
    "2026-12-21T09:30:00Z\n",
    "2026-12-21T09:30:00+00:00\n",
];

/// Texts in a form of a given instant that name no instant: the leap second `23:59:60` under each zone, the 30th of February with a fraction that ends in `0`, hour 24 with `+00:00`, and minute 60 with `+00:00`.
pub(crate) const GIVEN_REFUSED_FOR_CALENDAR: [&str; 5] = [
    "2026-12-31T23:59:60Z",
    "2026-12-31T23:59:60+00:00",
    "2026-02-30T09:30:00.500Z",
    "2026-12-21T24:00:00+00:00",
    "2026-12-21T09:60:00+00:00",
];
