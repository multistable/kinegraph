// SPDX-License-Identifier: Apache-2.0
//! An instant that a store's statement compares, written so that its bytes compare as the instants do. An adapter writes three so: the `not_before` of an [`Attempt`](runs::Attempt), the `at` of its [`FirstLimit`](crate::FirstLimit), and the `at` of a timer, as a [`Write::Timer`](crate::Write::Timer) gives it. The format writes an instant with as many digits of a fraction as it needs, none for a whole second, so `…:00Z` would compare after `…:00.5Z`, `Z` coming after `.`. Written here with nine digits of a fraction always, every such text has one width, since its year has four digits and it ends in `Z`, and two of them compare byte by byte as their instants do. An adapter keeps every other instant as the format writes it.

use runs::Instant;

/// The digits of a fraction of a second that an instant written here holds: to the nanosecond, as an instant holds it.
const DIGITS: usize = 9;

/// Returns `instant` written with nine digits of a fraction of a second, so that two such texts compare byte by byte as their instants do.
#[must_use]
pub fn compared(instant: Instant) -> String {
    let written = instant.to_string();
    let seconds = written.strip_suffix('Z').unwrap_or(&written);
    let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
    format!("{whole}.{fraction:0<DIGITS$}Z")
}

/// Returns the instant that `text` writes as [`compared`] writes one, or none where it is not so written.
#[must_use]
pub fn instant_of(text: &str) -> Option<Instant> {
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
