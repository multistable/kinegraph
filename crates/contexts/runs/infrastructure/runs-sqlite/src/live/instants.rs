// SPDX-License-Identifier: Apache-2.0
//! An instant that a statement compares, written so that its bytes compare as the instants do: an attempt's `ready_at` and `first_limit_at`, and a timer's `at`. The format writes an instant with as many digits of a fraction as it needs, none for a whole second, so `…:00Z` would compare after `…:00.5Z`, `Z` coming after `.`. Written here with nine digits of a fraction always, every such text has one width, since its year has four digits and it ends in `Z`, and two of them compare byte by byte as their instants do. Every other instant of these tables is kept as the format writes it.

use runs::Instant;

/// The digits of a fraction of a second that an instant written here holds: to the nanosecond, as an instant holds it.
const DIGITS: usize = 9;

/// Returns `instant` written with nine digits of a fraction of a second, so that two such texts compare byte by byte as their instants do.
pub(super) fn compared(instant: Instant) -> String {
    let written = instant.to_string();
    let seconds = written.strip_suffix('Z').unwrap_or(&written);
    let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
    format!("{whole}.{fraction:0<DIGITS$}Z")
}

/// Returns the instant that `text` writes as [`compared`] writes one, or none where it is not so written.
pub(super) fn instant_of(text: &str) -> Option<Instant> {
    let (whole, fraction) = text.strip_suffix('Z')?.split_once('.')?;
    if fraction.len() != DIGITS || !fraction.bytes().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    let fraction = fraction.trim_end_matches('0');
    let written = if fraction.is_empty() {
        format!("{whole}Z")
    } else {
        format!("{whole}.{fraction}Z")
    };
    written.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use runs::Instant;

    use super::{compared, instant_of};

    /// The first instant that an instant holds.
    const FIRST: &str = "0000-01-01T00:00:00Z";

    /// The last instant that an instant holds.
    const LAST: &str = "9999-12-31T23:59:59.999999999Z";

    /// The seconds from the first instant to one second past the last: the days of ten thousand years of the calendar, 3,652,425, of 86,400 seconds each.
    const SECONDS: u64 = 3_652_425 * 86_400;

    /// How many instants are made, beside the first, the last and those of each width of a fraction.
    const CASES: usize = 10_000;

    /// Returns `CASES` instants across the whole of what an instant holds, each a second and a nanosecond drawn from a generator of its own, so that the same instants are made at every run; with the first instant, the last, and one of each count of digits of a fraction, from none to nine.
    fn instants() -> Vec<Instant> {
        let first: Instant = FIRST.parse().unwrap();
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut instants: Vec<Instant> = (0..CASES)
            .map(|_| {
                let seconds = next() % SECONDS;
                let nanos = u32::try_from(next() % 1_000_000_000).unwrap();
                first.later_by(Duration::new(seconds, nanos))
            })
            .collect();
        instants.extend([first, LAST.parse().unwrap()]);
        instants.extend((0..=9).map(|digits: u32| {
            let nanos = if digits == 0 {
                0
            } else {
                10_u32.pow(9 - digits)
            };
            first.later_by(Duration::new(59, nanos))
        }));
        instants
    }

    /// An instant written as a statement compares it reads back as itself, its text has one width, and two such texts compare byte by byte as their instants do.
    ///
    /// Scenario: ten thousand instants drawn across the whole of what an instant holds, with the first instant, the last, and one of each count of digits of a fraction, are written as a statement compares them; the texts are read back, and sorted beside the instants.
    ///
    /// Expected behavior:
    /// - each text reads back as the instant that it was written from, and is 30 bytes long;
    /// - the texts sorted byte by byte stand in the order of their instants.
    #[test]
    fn an_instant_written_to_be_compared_reads_back_as_itself_and_compares_as_instants_do() {
        let instants = instants();
        for instant in &instants {
            let text = compared(*instant);
            assert_eq!(
                (instant_of(&text), text.len()),
                (Some(*instant), 30),
                "{text}"
            );
        }
        let mut by_text: Vec<(String, Instant)> = (instants.iter())
            .map(|instant| (compared(*instant), *instant))
            .collect();
        by_text.sort();
        let mut by_instant = instants.clone();
        by_instant.sort();
        let sorted: Vec<Instant> = by_text.into_iter().map(|(_, instant)| instant).collect();
        assert_eq!(sorted, by_instant);
    }

    /// A text not written as a statement compares an instant is no instant.
    ///
    /// Scenario: an instant as the format writes it with a fraction of one digit, one with no fraction, one whose fraction has eight digits, one with a letter in its fraction, and one with no `Z` are read.
    ///
    /// Expected behavior:
    /// - each is none.
    #[test]
    fn a_text_not_written_to_be_compared_is_no_instant() {
        for text in [
            "2026-12-24T09:30:00.5Z",
            "2026-12-24T09:30:00Z",
            "2026-12-24T09:30:00.50000000Z",
            "2026-12-24T09:30:00.50000000aZ",
            "2026-12-24T09:30:00.500000000",
        ] {
            assert_eq!(instant_of(text), None, "{text}");
        }
    }
}
