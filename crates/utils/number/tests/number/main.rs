// SPDX-License-Identifier: Apache-2.0
//! What a double is as a JSON number (types §2.6): whole where it has no fraction and its
//! magnitude is at most 2^53, else the double, and none where it is not finite; and what whole
//! number a JSON number is, and how a field is read so.

mod reading;

use kinegraph_number::{EXACT_UP_TO, exact_whole, json};

/// Returns how `double` is written as a JSON number, none where it is none.
fn written(double: f64) -> Option<String> {
    json(double).map(|number| number.to_string())
}

/// A double with no fraction and a magnitude of at most 2^53 is a whole number, both signs and
/// both ends of the range among them, and `-0` is `0`.
///
/// Scenario: 0, `-0`, 100, 2^53 and −2^53, each made a whole number and a JSON number.
///
/// Expected behavior:
/// - each is the whole number of its value, `-0` as `0`, and is written with no fraction.
#[test]
fn a_double_with_no_fraction_within_2_53_is_a_whole_number() {
    let exact = 9_007_199_254_740_992_i64;
    for (double, expected) in [
        (0.0, 0),
        (-0.0, 0),
        (100.0, 100),
        (EXACT_UP_TO, exact),
        (-EXACT_UP_TO, -exact),
    ] {
        assert_eq!(exact_whole(double), Some(expected), "{double}");
        assert_eq!(written(double), Some(expected.to_string()), "{double}");
    }
}

/// A double with a fraction, or a magnitude past 2^53, is no whole number, and is the double
/// itself as a JSON number, the largest finite double among them.
///
/// Scenario: 0.5, −2.5, 2^53 + 2 and its negative, and the largest finite double.
///
/// Expected behavior:
/// - none is a whole number that a double holds exactly;
/// - each is written as the double, with its fraction or its exponent.
#[test]
fn a_double_with_a_fraction_or_past_2_53_is_the_double_itself() {
    for (double, expected) in [
        (0.5, "0.5"),
        (-2.5, "-2.5"),
        (EXACT_UP_TO + 2.0, "9007199254740994.0"),
        (-(EXACT_UP_TO + 2.0), "-9007199254740994.0"),
        (f64::MAX, "1.7976931348623157e+308"),
    ] {
        assert_eq!(exact_whole(double), None, "{double}");
        assert_eq!(written(double).as_deref(), Some(expected), "{double}");
    }
}

/// A double that is not finite is no JSON number.
///
/// Scenario: NaN and both infinities.
///
/// Expected behavior:
/// - none is a whole number, and none is a JSON number.
#[test]
fn a_double_that_is_not_finite_is_no_json_number() {
    for double in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(exact_whole(double), None, "{double}");
        assert_eq!(json(double), None, "{double}");
    }
}
