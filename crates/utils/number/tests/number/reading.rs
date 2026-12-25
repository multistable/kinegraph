// SPDX-License-Identifier: Apache-2.0
//! What whole number a JSON number is (types §2.6): one written whole, or a double of no fraction within 64 bits, and how a field is read so.

use std::num::NonZeroU32;

use json_strategies::twins;
use kinegraph_number::{WholeNumber, read_whole, whole_number, whole_number_of};
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use serde::Deserialize;
use serde_json::{Number, Value, json};

/// Returns the whole numbers that the numbers of two values equal by construction are, side by side, each pair at one place.
fn paired(one: &Value, other: &Value) -> Vec<(Option<WholeNumber>, Option<WholeNumber>)> {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => {
            vec![(whole_number(one), whole_number(other))]
        }
        (Value::Array(ones), Value::Array(others)) => (ones.iter().zip(others))
            .flat_map(|(one, other)| paired(one, other))
            .collect(),
        (Value::Object(ones), Value::Object(others)) => (ones.iter())
            .filter_map(|(key, one)| others.get(key).map(|other| paired(one, other)))
            .flatten()
            .collect(),
        _ => Vec::new(),
    }
}

/// A whole number written `n` or `n.0` is one whole number.
///
/// Scenario: 256 pairs of values equal by construction, each whole number written `n` or `n.0` on each side, its side chosen on its own; the numbers at each place are read as whole numbers.
///
/// Expected behavior:
/// - at each place, both sides are the same whole number, or both are none.
#[test]
fn a_whole_number_written_whole_or_with_a_zero_fraction_is_one_whole_number() {
    TestRunner::default()
        .run(&twins(), |(one, other)| {
            for (one, other) in paired(&one, &other) {
                prop_assert_eq!(one, other);
            }
            Ok(())
        })
        .unwrap();
}

/// A double with a fraction is no whole number, however it is written.
///
/// Scenario: 256 whole numbers below 2^31, each with a fraction of 0.25, 0.5 or 0.75 added, read as a double and as a JSON number.
///
/// Expected behavior:
/// - neither is a whole number.
#[test]
fn a_double_with_a_fraction_is_no_whole_number() {
    let fractions = (proptest::prelude::any::<i32>(), 1..4_u8);
    TestRunner::default()
        .run(&fractions, |(whole, quarters)| {
            let double = f64::from(whole) + f64::from(quarters) / 4.0;
            let number = Number::from_f64(double).unwrap();
            prop_assert_eq!(whole_number_of(double), None);
            prop_assert_eq!(whole_number(&number), None);
            Ok(())
        })
        .unwrap();
}

/// A whole number is read within 64 bits, with a sign or with none, past 2^53 too, and `-0` is `0`.
///
/// Scenario: the edges of the range, each read from a double, or from a number written whole: 2^53, 2^63, −2^63, `1e19`, `-0`, 2^64, the double below −2^63, the largest and the least whole numbers of 64 bits and −2^63 + 1, each written whole, and the doubles that are not finite.
///
/// Expected behavior:
/// - 2^53, 2^63 and `1e19` are of no sign, −2^63 below zero, and `-0` is `0`;
/// - 2^64 and the double below −2^63 stand past the range, and are none, as are the doubles that are not finite;
/// - `u64::MAX`, `i64::MIN` and −2^63 + 1, written whole, are themselves.
#[test]
fn a_whole_number_is_read_within_64_bits_past_2_53_too() {
    for (double, expected) in [
        (
            9_007_199_254_740_992.0,
            Some(WholeNumber::Unsigned(1 << 53)),
        ),
        (
            9_223_372_036_854_775_808.0,
            Some(WholeNumber::Unsigned(1 << 63)),
        ),
        (
            -9_223_372_036_854_775_808.0,
            Some(WholeNumber::Signed(i64::MIN)),
        ),
        (
            1e19,
            Some(WholeNumber::Unsigned(10_000_000_000_000_000_000)),
        ),
        (-0.0, Some(WholeNumber::Unsigned(0))),
        (18_446_744_073_709_551_616.0, None),
        (-9_223_372_036_854_777_856.0, None),
        (f64::NAN, None),
        (f64::INFINITY, None),
        (f64::NEG_INFINITY, None),
    ] {
        assert_eq!(whole_number_of(double), expected, "{double}");
    }
    assert_eq!(
        whole_number(&Number::from(u64::MAX)),
        Some(WholeNumber::Unsigned(u64::MAX))
    );
    assert_eq!(
        whole_number(&Number::from(i64::MIN)),
        Some(WholeNumber::Signed(i64::MIN))
    );
    assert_eq!(
        whole_number(&Number::from(i64::MIN + 1)),
        Some(WholeNumber::Signed(i64::MIN + 1))
    );
}

/// A body whose fields `read_whole` reads.
#[derive(Debug, PartialEq, Deserialize)]
struct Fields {
    /// A whole number of no sign.
    #[serde(deserialize_with = "read_whole")]
    count: u32,
    /// A whole number of no zero, which may be left out.
    #[serde(default, deserialize_with = "read_whole")]
    attempt: Option<NonZeroU32>,
    /// A whole number with a sign, which may be left out.
    #[serde(default, deserialize_with = "read_whole")]
    offset: Option<i32>,
}

/// A list whose field `read_whole` reads.
#[derive(Debug, PartialEq, Deserialize)]
struct Listed {
    /// A list of whole numbers.
    #[serde(deserialize_with = "read_whole")]
    counts: Vec<u32>,
}

/// A field that `read_whole` reads takes a whole number written with a zero fraction, and leaves the rest to its type: its range, its zero, and what is inside a list.
///
/// Scenario: a count and an attempt are read written `2.0` and `2.5`, the count past its range and written `[2.0]`, the attempt written `0.0`, null and left out, and an offset written `-2.0` and `-2.5`, else left out; then a list of counts is read written `[2]` and `[2.0]`.
///
/// Expected behavior:
/// - `2.0` is read as `2`, for the count and the attempt alike, `-2.0` as `-2` for the offset, and an attempt left out or null, or an offset left out, is none;
/// - `2.5` for the count and the attempt, `1e10` and `[2.0]` for the count, `0.0` for the attempt and `-2.5` for the offset are refused;
/// - a list of counts written `[2]` is read, and one written `[2.0]` is refused.
#[test]
fn a_field_read_whole_takes_a_zero_fraction_and_leaves_the_rest_to_its_type() {
    let read = |value: Value| serde_json::from_value::<Fields>(value).ok();
    let two = NonZeroU32::new(2);
    assert_eq!(
        read(json!({"count": 2.0, "attempt": 2.0})),
        Some(Fields {
            count: 2,
            attempt: two,
            offset: None
        })
    );
    assert_eq!(
        read(json!({"count": 2, "attempt": null})),
        Some(Fields {
            count: 2,
            attempt: None,
            offset: None
        })
    );
    assert_eq!(
        read(json!({"count": 2})),
        Some(Fields {
            count: 2,
            attempt: None,
            offset: None
        })
    );
    assert_eq!(
        read(json!({"count": 2, "offset": -2.0})),
        Some(Fields {
            count: 2,
            attempt: None,
            offset: Some(-2)
        })
    );
    for refused in [
        json!({"count": 2.5}),
        json!({"count": 1e10}),
        json!({"count": 2, "attempt": 0.0}),
        json!({"count": 2, "attempt": 2.5}),
        json!({"count": 2, "offset": -2.5}),
        json!({"count": [2.0]}),
    ] {
        assert_eq!(read(refused.clone()), None, "{refused}");
    }

    let listed = |value: Value| serde_json::from_value::<Listed>(value).ok();
    assert_eq!(
        listed(json!({"counts": [2]})),
        Some(Listed { counts: vec![2] })
    );
    assert_eq!(listed(json!({"counts": [2.0]})), None);
}

/// A body whose wide fields `read_whole` reads.
#[derive(Debug, PartialEq, Deserialize)]
struct Wide {
    /// A whole number of no sign, of 64 bits.
    #[serde(default, deserialize_with = "read_whole")]
    count: Option<u64>,
    /// A whole number with a sign, of 64 bits.
    #[serde(default, deserialize_with = "read_whole")]
    offset: Option<i64>,
}

/// A field that `read_whole` reads refuses a number past the most, 2^53 − 1 in magnitude, though its type holds it.
///
/// Scenario: a count of 64 bits of no sign read from text written `9007199254740991`, `9007199254740991.0`, `9007199254740992`, `1e19`, `1e30` and `18446744073709551616`; an offset of 64 bits with a sign written `-9007199254740991` and `-9007199254740992`.
///
/// Expected behavior:
/// - the count is 2^53 − 1 written whole and written with a zero fraction, and the offset −(2^53 − 1);
/// - each of the others is refused, as an invalid value that says the most, past 2^64 as one of a double.
#[test]
fn a_field_read_whole_refuses_a_number_past_the_most() {
    let read = |text: &str| serde_json::from_str::<Wide>(text).map_err(|error| error.to_string());
    let most = 9_007_199_254_740_991;
    for taken in [
        r#"{"count": 9007199254740991}"#,
        r#"{"count": 9007199254740991.0}"#,
    ] {
        assert_eq!(
            read(taken),
            Ok(Wide {
                count: Some(most),
                offset: None
            }),
            "{taken}"
        );
    }
    assert_eq!(
        read(r#"{"offset": -9007199254740991}"#),
        Ok(Wide {
            count: None,
            offset: Some(-9_007_199_254_740_991)
        })
    );
    for (refused, unexpected) in [
        (
            r#"{"count": 9007199254740992}"#,
            "integer `9007199254740992`",
        ),
        (r#"{"count": 1e19}"#, "integer `10000000000000000000`"),
        (r#"{"count": 1e30}"#, "floating point `1e+30`"),
        (
            r#"{"count": 18446744073709551616}"#,
            "floating point `1.8446744073709552e+19`",
        ),
        (
            r#"{"offset": -9007199254740992}"#,
            "integer `-9007199254740992`",
        ),
    ] {
        let error = read(refused).unwrap_err();
        let said = format!(
            "invalid value: {unexpected}, expected a number of at most {most} in magnitude"
        );
        assert!(error.starts_with(&said), "{refused}: {error}");
    }
}
