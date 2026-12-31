// SPDX-License-Identifier: Apache-2.0
//! A span of time (converting §6), which the old format wrote in the form of ISO 8601 or as seconds, as the number of seconds that this format counts.
//!
//! Of the form of ISO 8601 a span has weeks, days, hours, minutes and seconds, the last that it states with a part or without, and a sign or none. A year and a month hold no one number of seconds, so a span that states either is of no form that a row names. The count is worked out in whole numbers, and is written as exactly as the span is.

use output::LeftWhat;

use crate::fields::{Fields, Made};
use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::said::Said;

/// The parts of a span before its `T`, each with its seconds.
const DAYS: &[(char, i128)] = &[('W', 604_800), ('D', 86_400)];

/// The parts of a span after its `T`, each with its seconds.
const HOURS: &[(char, i128)] = &[('H', 3_600), ('M', 60), ('S', 1)];

/// The most digits that a part of a span is read with, before its point and after it.
const DIGITS: usize = 12;

/// Adds to `made`, as `after_seconds`, the seconds of `after` of `fields`, where they state it; or what it is as it stood, said to be left, where it is no span.
pub(super) fn after(fields: &mut Fields<'_>, made: &mut Made, said: &mut Said) {
    let Some(old) = fields.take("after") else {
        return;
    };
    match seconds(old) {
        Some(seconds) => made.put("after_seconds", New::bare(seconds, Origin::of(old))),
        None => made.leave("after_seconds", old, LeftWhat::Value, said),
    }
}

/// Returns the number of seconds of `old`, as a text of JSON, where it is a span.
pub(super) fn seconds(old: &Old) -> Option<String> {
    match &old.json {
        Json::Number(text) => Some(text.clone()),
        Json::Text(text) => counted(text),
        Json::Null | Json::Bool(_) | Json::List(_) | Json::Object(_) => None,
    }
}

/// Returns whether `old` is a span of no time.
pub(super) fn is_zero(old: &Old) -> bool {
    let seconds = seconds(old).and_then(|text| text.parse::<f64>().ok());
    seconds.is_some_and(|seconds| seconds == 0.0)
}

/// Returns the number of seconds of the span `text`, in the form of ISO 8601, with as many digits after its point as it needs; a point stands in its last part alone, with a digit after it.
fn counted(text: &str) -> Option<String> {
    let (sign, span) = match text.strip_prefix('-') {
        Some(span) => ("-", span),
        None => ("", text.strip_prefix('+').unwrap_or(text)),
    };
    let span = span.strip_prefix('P')?;
    let (days, hours) = match span.split_once('T') {
        Some((days, hours)) => (days, Some(hours)),
        None => (span, None),
    };
    if hours.is_some_and(str::is_empty) || (days.is_empty() && hours.is_none()) {
        return None;
    }
    let ends = |(_, part): (&str, &str)| {
        let unit = part.trim_start_matches(|character: char| character.is_ascii_digit());
        unit.chars().count() == 1 && unit != part
    };
    if !span.split_once('.').is_none_or(ends) {
        return None;
    }
    let scale = 10_i128.pow(u32::try_from(DIGITS).ok()?);
    let sum = parts(days, DAYS)? + parts(hours.unwrap_or_default(), HOURS)?;
    let (whole, part) = (sum / scale, sum % scale);
    let sign = if sum == 0 { "" } else { sign };
    if part == 0 {
        return Some(format!("{sign}{whole}"));
    }
    let part = format!("{part:0DIGITS$}");
    Some(format!("{sign}{whole}.{}", part.trim_end_matches('0')))
}

/// Returns the seconds, in parts of one second as [`DIGITS`] digits after a point count them, of `text`, the parts of a span on one side of its `T`, each of `units` once at most and in their order.
fn parts(text: &str, units: &[(char, i128)]) -> Option<i128> {
    let (mut sum, mut rest, mut units) = (0, text, units.iter());
    while !rest.is_empty() {
        let end = rest.find(|character: char| !(character.is_ascii_digit() || character == '.'))?;
        let (number, after) = rest.split_at_checked(end)?;
        let mut characters = after.chars();
        let unit = characters.next()?;
        let (_, seconds) = units.find(|(name, _)| *name == unit)?;
        rest = characters.as_str();
        let (whole, part) = number.split_once('.').unwrap_or((number, ""));
        if whole.is_empty() || whole.len() > DIGITS || part.len() > DIGITS {
            return None;
        }
        let digits: i128 = format!("{whole}{part:0<DIGITS$}").parse().ok()?;
        sum += digits * seconds;
    }
    Some(sum)
}

#[cfg(test)]
mod tests {
    use super::counted;

    /// A span in the form of ISO 8601 is its count of seconds, a part of a second with it, and a text of another form is none.
    ///
    /// Scenario: spans of hours, of days, of days and hours and minutes and seconds, of weeks, with a part of a second and with half an hour, of no time and with a sign; and texts that are no such span: empty, of digits alone, with no part, with a year, with a month, with parts out of their order, with a part before the last, and with a word.
    ///
    /// Expected behavior:
    /// - each span is its seconds, written with no more digits than it needs;
    /// - each other text gives none.
    #[test]
    fn a_span_is_its_count_of_seconds() {
        let spans = [
            ("PT72H", "259200"),
            ("P3D", "259200"),
            ("P1DT2H3M4S", "93784"),
            ("P2W", "1209600"),
            ("PT0.25S", "0.25"),
            ("PT1.5H", "5400"),
            ("PT0S", "0"),
            ("-PT0S", "0"),
            ("-PT30S", "-30"),
        ];
        for (span, seconds) in spans {
            assert_eq!(counted(span).as_deref(), Some(seconds), "{span}");
        }
        let others = [
            "", "72", "P", "PT", "P1Y", "P1M", "PT1S2H", "PT1.5H3M", "P1.5DT1H", "soon", "PT1",
            "PT.5S",
        ];
        for other in others {
            assert_eq!(counted(other), None, "{other}");
        }
    }
}
