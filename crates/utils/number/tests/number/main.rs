// SPDX-License-Identifier: Apache-2.0
//! What a double is as a JSON number (types §2.6): whole where it has no fraction and its
//! magnitude is at most 2^53, else the double, and none where it is not finite; and what whole
//! number a JSON number is, and how a field is read so; and what a count from 1 is as a
//! published number held in 32 bits.

mod reading;

use kinegraph_number::{EXACT_UP_TO, counted, exact_whole, json};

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

/// A count from 1 is written as itself, and one past the most of 32 bits, or 0, which no count from 1 is, as that most (types §2.6).
///
/// Scenario: the counts 0, 1, 4,294,967,295, 4,294,967,296 and the most of a `usize` are each written as a published number held in 32 bits.
///
/// Expected behavior:
/// - 0 is 4,294,967,295;
/// - 1 is 1;
/// - 4,294,967,295 is itself;
/// - 4,294,967,296 is 4,294,967,295;
/// - the most of a `usize` is 4,294,967,295.
#[test]
fn a_count_past_the_most_or_of_0_is_written_as_the_most() {
    let most = usize::try_from(u32::MAX).unwrap();

    let written = [0, 1, most, most + 1, usize::MAX].map(|count| counted(count).get());

    assert_eq!(written, [u32::MAX, 1, u32::MAX, u32::MAX, u32::MAX]);
}
