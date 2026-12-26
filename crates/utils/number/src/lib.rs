// SPDX-License-Identifier: Apache-2.0
//! What a double is as a JSON number, and what whole number a JSON number is, by types §2.6, and what a count from 1 is as a published number held in 32 bits, and no other arithmetic: written as a whole number where it has no fraction and its magnitude is at most 2^53, [`EXACT_UP_TO`], so that `100` is written `100` and never `100.0`, and `-0` is `0`; else the double itself, where it is finite. Either is one value with the double, as the canonical form writes it.
//!
//! A double that is not finite is no JSON number, and [`json`] gives none: what that means is its reader's to say, as an expression's failure or a number that no double holds. The crate knows one failure of a reader alone: `read_whole` refuses a number past [`MOST_AGREED`], and else only what the type that it reads refuses once a number of no fraction is written whole, though not always in that type's words.
//!
//! A JSON number is read as the whole number that it is, by types §2.6, where "`1` and `1.0` are the same value": [`whole_number`] gives the whole number of 64 bits, with a sign or with none, that a number written whole or a double of no fraction is, past 2^53 too, where [`exact_whole`] stops, since a double of no fraction is a whole value however large it is; and [`read_whole`] reads a field so, refusing one past [`MOST_AGREED`], past which no published number is, and leaving the field's range and its zero to its type's own reader.
//!
//! ```
//! use kinegraph_number::{exact_whole, json};
//!
//! assert_eq!(json(100.0).map(|number| number.to_string()).as_deref(), Some("100"));
//! assert_eq!(exact_whole(-0.0), Some(0));
//! assert_eq!(json(f64::NAN), None);
//! ```

use std::num::NonZeroU32;

use serde::de::{DeserializeOwned, Error as _, Unexpected};
use serde::{Deserialize, Deserializer};
use serde_json::{Number, Value};

/// The largest magnitude to which every whole number is a double: 2^53 (types §2.6).
pub const EXACT_UP_TO: f64 = 9_007_199_254_740_992.0;

/// The most of every published number but a value and one held in 32 bits: 2^53 − 1, one less
/// than [`EXACT_UP_TO`], since 2^53 is the last whole number that a double holds exactly, and
/// 2^53 − 1 the last on which every reader agrees, as a reader of doubles reads 2^53 + 1 as 2^53
/// (types §2.6).
pub const MOST_AGREED: u64 = 9_007_199_254_740_991;

/// [`MOST_AGREED`] as a double, which holds 2^53 − 1 exactly: the most of a number that a reader
/// compares as a double.
#[expect(clippy::cast_precision_loss, reason = "2^53 − 1 is a double exactly")]
pub const MOST_AGREED_DOUBLE: f64 = MOST_AGREED as f64;

/// Returns the whole number that `double` holds exactly, where it has no fraction and its
/// magnitude is at most [`EXACT_UP_TO`], `-0` as `0`: a whole number is exact up to 2^53
/// (types §2.6). None where it has a fraction, its magnitude is past 2^53, or it is not finite.
#[must_use]
pub fn exact_whole(double: f64) -> Option<i64> {
    if double.fract() != 0.0 || double.abs() > EXACT_UP_TO {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a double with no fraction and a magnitude of at most 2^53 is an i64 exactly"
    )]
    let whole = double as i64;
    Some(whole)
}

/// Returns `double` as a JSON number: the whole number that [`exact_whole`] gives, where it
/// gives one, so that it is written with no fraction; else the double itself, where it is
/// finite; none where it is not.
#[must_use]
pub fn json(double: f64) -> Option<Number> {
    match exact_whole(double) {
        Some(whole) => Some(Number::from(whole)),
        None => Number::from_f64(double),
    }
}

/// A whole number of 64 bits that a JSON number is: one of no sign, or one below zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WholeNumber {
    /// One of no sign.
    Unsigned(u64),
    /// One below zero.
    Signed(i64),
}

/// The first double past the whole numbers of 64 bits of no sign, 2 to the 64th.
const PAST_UNSIGNED: f64 = 18_446_744_073_709_551_616.0;

/// The least whole number of 64 bits with a sign, -2 to the 63rd, as a double.
const LEAST_SIGNED: f64 = -9_223_372_036_854_775_808.0;

/// Returns the whole number of 64 bits that a double is, where it has no fraction and stands
/// within the range of a whole number of 64 bits, with a sign or with none, so that `1.0` is `1`
/// (types §2.6), `-0` as `0`; none where it has a fraction, stands past that range, or is not
/// finite.
///
/// It reads a double past 2^53 too: one with no fraction is a whole number however large within
/// 64 bits, as `1e19` is, and where the text that it was read from named another, the double had
/// already rounded it, since a whole number is exact up to 2^53 alone (types §2.6), so the number
/// read is the double's.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the double has no fraction and stands within the type's range, so the cast is exact"
)]
#[must_use]
pub fn whole_number_of(double: f64) -> Option<WholeNumber> {
    // The fraction of a double that is not finite is NaN, which is not 0, so it is none here too.
    if double.fract() != 0.0 {
        None
    } else if (0.0..PAST_UNSIGNED).contains(&double) {
        Some(WholeNumber::Unsigned(double as u64))
    } else if (LEAST_SIGNED..0.0).contains(&double) {
        Some(WholeNumber::Signed(double as i64))
    } else {
        None
    }
}

/// Returns the whole number that a JSON number is: one written whole, or a double that
/// [`whole_number_of`] reads as one; none otherwise.
#[must_use]
pub fn whole_number(number: &Number) -> Option<WholeNumber> {
    if let Some(unsigned) = number.as_u64() {
        Some(WholeNumber::Unsigned(unsigned))
    } else if let Some(signed) = number.as_i64() {
        Some(WholeNumber::Signed(signed))
    } else {
        number.as_f64().and_then(whole_number_of)
    }
}

/// Reads a `T` from a value that is first written whole where it is a number that
/// [`whole_number`] reads as a whole number (types §2.6), so that a field of a whole type, an
/// option of one among them, takes `2.0` as `2`, and refuses `2.5`, a number past its range, or
/// `0` for a type of no zero, as `T`'s own reader does, and a number whose magnitude is past
/// [`MOST_AGREED`], as every reader of a published number does (types §2.6), whatever `T` holds.
/// For `#[serde(deserialize_with = "…")]`.
///
/// It reads no deeper than the value itself: any other value, a list or an object among them,
/// goes to `T`'s reader as it stands, so a number inside it is read as `T` reads it.
///
/// # Errors
///
/// Fails where the value is a number whose magnitude is past [`MOST_AGREED`], as an "invalid
/// value" that says the most; where `T`'s reader refuses the value; or where the value is not
/// read as a JSON value at all. The error is not always the one that `T`'s reader would give
/// alone:
/// - a number of no fraction is refused as the whole number that it is, so `0.0` for a type of
///   no zero is refused as an "invalid value: integer `0`";
/// - where the deserializer places an error, as `serde_json::from_str` does, it is placed where
///   the value ends;
/// - the value is read entire before `T`'s reader sees it, so a list nested past `serde_json`'s
///   limit of depth fails with "recursion limit exceeded", where `T`'s reader may have refused
///   the list at once.
pub fn read_whole<'de, D: Deserializer<'de>, T: DeserializeOwned>(
    deserializer: D,
) -> Result<T, D::Error> {
    let value = Value::deserialize(deserializer)?;
    let Some(number) = value.as_number() else {
        return T::deserialize(value).map_err(D::Error::custom);
    };
    let value = match (whole_number(number), number.as_f64()) {
        (Some(WholeNumber::Unsigned(unsigned)), _) if unsigned <= MOST_AGREED => {
            Value::from(unsigned)
        }
        (Some(WholeNumber::Signed(signed)), _) if signed.unsigned_abs() <= MOST_AGREED => {
            Value::from(signed)
        }
        (Some(WholeNumber::Unsigned(unsigned)), _) => {
            return Err(past(Unexpected::Unsigned(unsigned)));
        }
        (Some(WholeNumber::Signed(signed)), _) => {
            return Err(past(Unexpected::Signed(signed)));
        }
        // Every double past 2^53 has no fraction, so one that is no whole number of 64 bits is
        // past the most where it is past 2^53.
        (None, Some(double)) if double.abs() > EXACT_UP_TO => {
            return Err(past(Unexpected::Float(double)));
        }
        (None, _) => value,
    };
    T::deserialize(value).map_err(D::Error::custom)
}

/// Returns `count`, a count from 1, as a published number held in 32 bits writes it (types
/// §2.6): the count itself, or the most that is written, 4,294,967,295, where the count is past
/// it or is 0, which no count from 1 is.
///
/// ```
/// use kinegraph_number::counted;
///
/// assert_eq!(counted(3).get(), 3);
/// assert_eq!(counted(usize::MAX).get(), u32::MAX);
/// assert_eq!(counted(0).get(), u32::MAX);
/// ```
#[must_use]
pub fn counted(count: usize) -> NonZeroU32 {
    let count = u32::try_from(count).ok().and_then(NonZeroU32::new);
    count.unwrap_or(NonZeroU32::MAX)
}

/// The error of a number past [`MOST_AGREED`], as `unexpected`, an "invalid value" that says the
/// most.
fn past<E: serde::de::Error>(unexpected: Unexpected<'_>) -> E {
    let expected = format!("a number of at most {MOST_AGREED} in magnitude");
    E::invalid_value(unexpected, &expected.as_str())
}
