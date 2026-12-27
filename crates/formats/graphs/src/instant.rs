// SPDX-License-Identifier: Apache-2.0
//! An instant as the engine writes it: text in the form of RFC 3339, in UTC, in the one form that types §2.6 gives what the engine writes (worker §2).
//!
//! An [`Instant`] is made by reading a text, where only the one form that it writes becomes one, so an instant that is read writes the text that it was read from; or from the system's time, by [`Instant::of`], to the nanosecond. It holds the date and the time of day in UTC, from the first instant of the year 0 to the last of the year 9999, which are all that the form can write. An instant holds a second to the nanosecond, and is written as one text (types §2.6): its fraction holds 1 to 9 digits, the last of them not `0`, a whole second is written with none, and its seconds are `00` to `59`. This reader reads what the engine writes. An instant that the engine did not write, such as a scenario's `at`, is a [`GivenInstant`]: it may be written in two more ways (types §2.6), and holds an [`Instant`], which it writes.

use std::fmt;
use std::str::FromStr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jiff::SignedDuration;
use jiff::civil::DateTime;
use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Number;

/// The pattern that the schema states for an instant: the form that [`Instant::from_str`] reads, and no other. `$` is the end of the text, and a validator whose `$` also stands before a closing line feed takes an instant with one, which the reader refuses. A pattern cannot know the calendar, so a text of the form that names no instant matches it, and the reader refuses it.
const WRITTEN_AS_AN_INSTANT: &str =
    r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]{0,8}[1-9])?Z$";

/// The pattern that the schema states for a given instant: the forms that [`GivenInstant::from_str`] reads, and no other. As for [`Instant`], a pattern cannot know the calendar.
const GIVEN_AS_AN_INSTANT: &str =
    r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]{1,9})?(Z|\+00:00)$";

/// An instant, as the engine writes it: text in the form of RFC 3339, in UTC, written `YYYY-MM-DDTHH:MM:SSZ`, with a fraction of a second of 1 to 9 digits, the last of them not `0`, after the seconds where it has one; its seconds are `00` to `59` (types §2.6). It names an instant to the nanosecond.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, JsonSchema)]
pub struct Instant(#[schemars(with = "String", pattern(WRITTEN_AS_AN_INSTANT))] DateTime);

/// An instant that the engine did not write, such as a scenario's `at` (types §2.6): text in the form of RFC 3339, in UTC, written `YYYY-MM-DDTHH:MM:SS`, with a fraction of a second of 1 to 9 digits after the seconds where it has one, its last digit `0` or not, and then `Z` or `+00:00`; its seconds are `00` to `59`. It holds the instant that it names, and is written as the engine writes one, so `2026-12-21T09:30:00.500+00:00` is written `2026-12-21T09:30:00.5Z`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, JsonSchema)]
pub struct GivenInstant(#[schemars(with = "String", pattern(GIVEN_AS_AN_INSTANT))] Instant);

/// Why a text is not an instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAnInstant {
    /// The text is not written in a form that its reader reads: for an [`Instant`], `YYYY-MM-DDTHH:MM:SSZ`, with a fraction of 1 to 9 digits after the seconds where it has one, the last of them not `0`; for a [`GivenInstant`], that form, or one whose fraction ends in `0`, or one with `+00:00` where `Z` stands.
    Form,
    /// The text has the form, and names no instant: a day that the calendar does not have, an hour past 23, or a minute or a second past 59, a leap second among them.
    Calendar,
}

impl Instant {
    /// Returns the instant that `time`, the system's time, names, to the nanosecond: the first instant of the year 0 where `time` is before it, and the last of the year 9999 where it is after it, since the form writes no other.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::{Duration, UNIX_EPOCH};
    ///
    /// use kinegraph_graphs::Instant;
    ///
    /// let time = UNIX_EPOCH + Duration::from_millis(1_797_931_800_250);
    /// assert_eq!(Instant::of(time).to_string(), "2026-12-22T09:30:00.25Z");
    /// ```
    #[must_use]
    pub fn of(time: SystemTime) -> Self {
        let epoch = DateTime::constant(1970, 1, 1, 0, 0, 0, 0);
        // A span past the longest that jiff holds reaches past the first or the last instant from the epoch, so it is taken as that longest one, and the move saturates.
        let span =
            |length: Duration| SignedDuration::try_from(length).unwrap_or(SignedDuration::MAX);
        let at = match time.duration_since(UNIX_EPOCH) {
            Ok(after) => epoch.saturating_add(span(after)),
            Err(before) => epoch.saturating_sub(span(before.duration())),
        };
        Self(at.max(DateTime::constant(0, 1, 1, 0, 0, 0, 0)))
    }

    /// Returns the instant `by` later, to the nanosecond, or the last instant that can be written, the last nanosecond of the year 9999, where that would be past it.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use kinegraph_graphs::{Instant, NotAnInstant};
    ///
    /// let at: Instant = "2026-12-21T09:30:00.25Z".parse()?;
    /// let day = Duration::from_hours(24);
    /// assert_eq!(at.later_by(day).to_string(), "2026-12-22T09:30:00.25Z");
    /// # Ok::<(), NotAnInstant>(())
    /// ```
    #[must_use]
    pub fn later_by(self, by: Duration) -> Self {
        // A duration past the longest that jiff holds is past the last instant from any instant, so it is taken as that longest one, and the move saturates.
        let by = SignedDuration::try_from(by).unwrap_or(SignedDuration::MAX);
        Self(self.0.saturating_add(by))
    }

    /// Returns the seconds from `earlier` to this instant, as a number (types §2.6), less than 0 where `earlier` is after this instant. Where the two are a whole number of seconds apart it is that integer. Otherwise it is the nearest double to the seconds, so that past about 104 days apart a fraction of some nanoseconds is lost; and where that double has no fraction, it is given as the integer that it is, since `1` and `1.0` are one value.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::{Instant, NotAnInstant};
    ///
    /// let set_at: Instant = "2026-12-21T09:30:00Z".parse()?;
    /// let at: Instant = "2026-12-22T09:30:00.5Z".parse()?;
    /// assert_eq!(at.seconds_since(set_at).to_string(), "86400.5");
    /// # Ok::<(), NotAnInstant>(())
    /// ```
    #[must_use]
    pub fn seconds_since(self, earlier: Self) -> Number {
        let between = self.0.duration_since(earlier.0);
        let nanos = between.subsec_nanos();
        if nanos == 0 {
            return Number::from(between.as_secs());
        }
        // The nearest double to the seconds is read from their exact decimal, the whole seconds and the nine digits of the nanoseconds, which rounds once; adding the nanoseconds over 10^9 to the seconds would round twice.
        let sign = if between.is_negative() { "-" } else { "" };
        let decimal = format!(
            "{sign}{}.{:09}",
            between.as_secs().unsigned_abs(),
            nanos.unsigned_abs()
        );
        // The decimal is always read, and its double is finite, since two instants are less than 2^39 seconds apart: the whole seconds stand where a number cannot be missing.
        (decimal.parse().ok())
            .and_then(number::json)
            .unwrap_or_else(|| Number::from(between.as_secs()))
    }

    /// Returns the whole milliseconds from the Unix epoch, `1970-01-01T00:00:00Z`, to this instant, a part of a millisecond left out, as a UUID of version 7 counts its time (RFC 9562 §5.7); 0 for an instant before the epoch, which such a UUID cannot count.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::{Instant, NotAnInstant};
    ///
    /// let at: Instant = "2026-12-22T09:30:00.2509Z".parse()?;
    /// assert_eq!(at.unix_milliseconds(), 1_797_931_800_250);
    /// let before: Instant = "1969-12-31T23:59:59Z".parse()?;
    /// assert_eq!(before.unix_milliseconds(), 0);
    /// # Ok::<(), NotAnInstant>(())
    /// ```
    #[must_use]
    pub fn unix_milliseconds(self) -> u64 {
        let since = self
            .0
            .duration_since(DateTime::constant(1970, 1, 1, 0, 0, 0, 0));
        u64::try_from(since.as_millis()).unwrap_or(0)
    }
}

/// Returns `seconds` as a duration, as the engine takes the seconds that it adds to an instant (types §2.6): to the nearest nanosecond, and to the even one of two that are equally near. More seconds than a duration holds, about 584 billion years, are the longest duration: from any instant it reaches past the last, and [`Instant::later_by`] it is the last, as the page has it. There is none where `seconds` is below 0 or is no number.
///
/// A retry's wait and the wait that a failure names are both read by it, so that the two are one rule.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use kinegraph_graphs::duration_of;
///
/// assert_eq!(duration_of(1.5), Some(Duration::from_millis(1_500)));
/// assert_eq!(duration_of(1e30), Some(Duration::MAX));
/// assert_eq!(duration_of(-1.0), None);
/// ```
#[must_use]
pub fn duration_of(seconds: f64) -> Option<Duration> {
    // The standard library refuses seconds below 0, seconds that are no number, and more seconds than a duration holds; of the three, only the last are above 0.
    Duration::try_from_secs_f64(seconds)
        .ok()
        .or_else(|| (seconds > 0.0).then_some(Duration::MAX))
}

impl FromStr for Instant {
    type Err = NotAnInstant;

    /// Reads an instant, and refuses a text that is not written in its one form, or that names no instant.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::{Instant, NotAnInstant};
    ///
    /// let at: Instant = "2026-12-21T09:30:00.25Z".parse()?;
    /// assert_eq!(at.to_string(), "2026-12-21T09:30:00.25Z");
    /// assert_eq!("2026-12-21T09:30:00+00:00".parse::<Instant>(), Err(NotAnInstant::Form));
    /// assert_eq!("2026-02-30T09:30:00Z".parse::<Instant>(), Err(NotAnInstant::Calendar));
    /// # Ok::<(), NotAnInstant>(())
    /// ```
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let written = text
            .strip_suffix('Z')
            .filter(|written| is_written_as_an_instant(written, Fraction::EndsInOneToNine))
            .ok_or(NotAnInstant::Form)?;
        civil(written).map(Self)
    }
}

impl GivenInstant {
    /// Returns the instant that it names.
    #[must_use]
    pub fn instant(self) -> Instant {
        self.0
    }
}

impl FromStr for GivenInstant {
    type Err = NotAnInstant;

    /// Reads a given instant: in an [`Instant`]'s one form, or with a fraction that ends in `0`, or with `+00:00` where `Z` stands (types §2.6). It refuses any other text, and one that names no instant.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_graphs::{GivenInstant, NotAnInstant};
    ///
    /// let at: GivenInstant = "2026-12-21T09:30:00.500+00:00".parse()?;
    /// assert_eq!(at.to_string(), "2026-12-21T09:30:00.5Z");
    /// assert_eq!("2026-12-21T09:30:00+01:00".parse::<GivenInstant>(), Err(NotAnInstant::Form));
    /// # Ok::<(), NotAnInstant>(())
    /// ```
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let written = text
            .strip_suffix('Z')
            .or_else(|| text.strip_suffix("+00:00"))
            .filter(|written| is_written_as_an_instant(written, Fraction::AnyDigits))
            .ok_or(NotAnInstant::Form)?;
        civil(written).map(|at| Self(Instant(at)))
    }
}

/// Reads the date and the time of day that `written` names, a text whose form is judged, or refuses it for the calendar.
fn civil(written: &str) -> Result<DateTime, NotAnInstant> {
    // jiff reads a leap second as the second before it, so a second of 60 is refused before jiff reads it.
    if written.get(17..19) == Some("60") {
        return Err(NotAnInstant::Calendar);
    }
    written
        .parse::<DateTime>()
        .map_err(|_| NotAnInstant::Calendar)
}

/// What the last digit of an instant's fraction may be.
#[derive(Clone, Copy)]
enum Fraction {
    /// 1 to 9, as the engine writes it.
    EndsInOneToNine,
    /// Any digit, as a given instant may be written.
    AnyDigits,
}

/// Returns whether `written`, an instant's text without its `Z` or its offset, is written `YYYY-MM-DDTHH:MM:SS`, with a fraction of 1 to 9 digits, whose last is as `fraction` says, where it has one.
fn is_written_as_an_instant(written: &str, fraction: Fraction) -> bool {
    let shape = b"0000-00-00T00:00:00";
    let Some((whole, written_fraction)) = written.as_bytes().split_at_checked(shape.len()) else {
        return false;
    };
    whole.iter().zip(shape).all(|(byte, shape)| match shape {
        b'0' => byte.is_ascii_digit(),
        _ => byte == shape,
    }) && match written_fraction {
        [] => true,
        [b'.', digits @ ..] => {
            (1..=9).contains(&digits.len())
                && digits.iter().all(u8::is_ascii_digit)
                && match fraction {
                    Fraction::EndsInOneToNine => digits.last() != Some(&b'0'),
                    Fraction::AnyDigits => true,
                }
        }
        [_, ..] => false,
    }
}

impl fmt::Display for Instant {
    /// Writes the instant in its one form.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}Z", self.0)
    }
}

impl Serialize for Instant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Instant {
    /// Reads an instant as [`Instant::from_str`] does, so a text that it refuses is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(|why| match why {
            NotAnInstant::Form => D::Error::custom("not written as an instant"),
            NotAnInstant::Calendar => D::Error::custom("names no instant"),
        })
    }
}

impl fmt::Display for GivenInstant {
    /// Writes the instant that it names, in the engine's one form.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl Serialize for GivenInstant {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for GivenInstant {
    /// Reads a given instant as [`GivenInstant::from_str`] does, so a text that it refuses is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(|why| match why {
            NotAnInstant::Form => D::Error::custom("not written as a given instant"),
            NotAnInstant::Calendar => D::Error::custom("names no instant"),
        })
    }
}
