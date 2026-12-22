// SPDX-License-Identifier: Apache-2.0
//! What a double is as a JSON number, by types §2.6, and no other arithmetic: a whole number where it has no fraction and its magnitude is at most 2^53, [`MOST_WHOLE`], so that `100` is written `100` and never `100.0`, and `-0` is `0`; else the double itself, where it is finite. Either is one value with the double, as the canonical form writes it.
//!
//! A double that is not finite is no JSON number, and [`json`] gives none: what that means is its reader's to say, as an expression's failure or a number that no double holds. The crate knows no failure of any reader.
//!
//! ```
//! use kinegraph_number::{json, whole};
//!
//! assert_eq!(json(100.0).map(|number| number.to_string()).as_deref(), Some("100"));
//! assert_eq!(whole(-0.0), Some(0));
//! assert_eq!(json(f64::NAN), None);
//! ```

use serde_json::Number;

/// The largest magnitude to which every whole number is a double: 2^53 (types §2.6).
pub const MOST_WHOLE: f64 = 9_007_199_254_740_992.0;

/// Returns `double` as a whole number, where it has no fraction and its magnitude is at most
/// [`MOST_WHOLE`], `-0` as `0`; none where it is not one, or not finite.
#[must_use]
pub fn whole(double: f64) -> Option<i64> {
    if double.fract() != 0.0 || double.abs() > MOST_WHOLE {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a double with no fraction and a magnitude of at most 2^53 is an i64 exactly"
    )]
    let whole = double as i64;
    Some(whole)
}

/// Returns `double` as a JSON number: the whole number that [`whole`] gives, where it gives one,
/// so that it is written with no fraction; else the double itself, where it is finite; none
/// where it is not.
#[must_use]
pub fn json(double: f64) -> Option<Number> {
    match whole(double) {
        Some(whole) => Some(Number::from(whole)),
        None => Number::from_f64(double),
    }
}
