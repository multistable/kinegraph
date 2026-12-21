// SPDX-License-Identifier: Apache-2.0
//! Every pair that `twins` gives differs as it says: each whole number written as a whole number or as a fraction, on each side on its own, and an object's keys in the reverse order on the other side. Then the pairs that `lookalikes` gives, and the values that `values` gives.

#[cfg(test)]
mod lookalikes;
#[cfg(test)]
mod values;

use kinegraph_json_strategies::twins;
use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::{Reason, TestRunner};
use serde_json::Value;

/// The number of pairs that each test draws.
const DRAWN: usize = 256;

/// How a number is written: as a whole number, as a whole number with the fraction `.0`, or as any other number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Writing {
    /// Written as `n`.
    Whole,
    /// Written as `n.0`.
    Fraction,
    /// Written in any other way, such as `1.25`.
    Other,
}

/// Returns the first pairs that `twins` gives from proptest's fixed seed, the same on every run, or the reason it gave none.
fn drawn() -> Result<Vec<(Value, Value)>, Reason> {
    let mut runner = TestRunner::deterministic();
    let twins = twins();
    (0..DRAWN)
        .map(|_| twins.new_tree(&mut runner).map(|tree| tree.current()))
        .collect()
}

/// Returns the two values and every two items or fields that stand at the same position in both: the same index of two lists, or the same key of two objects.
fn shared<'a>(one: &'a Value, other: &'a Value) -> Vec<(&'a Value, &'a Value)> {
    let mut found = vec![(one, other)];
    match (one, other) {
        (Value::Array(ones), Value::Array(others)) => {
            for (one, other) in ones.iter().zip(others) {
                found.extend(shared(one, other));
            }
        }
        (Value::Object(ones), Value::Object(others)) => {
            for (key, one) in ones {
                if let Some(other) = others.get(key) {
                    found.extend(shared(one, other));
                }
            }
        }
        _ => {}
    }
    found
}

/// Returns how `text`, a number's written text, writes it.
fn writing(text: &str) -> Writing {
    let whole = |text: &str| {
        let digits = text.strip_prefix('-').unwrap_or(text);
        !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
    };
    if whole(text) {
        Writing::Whole
    } else if text.strip_suffix(".0").is_some_and(whole) {
        Writing::Fraction
    } else {
        Writing::Other
    }
}

/// Every pair writes each number alike on both sides, or one whole number as `n` on one side and as `n.0` on the other, and each side's writing is chosen on its own.
///
/// Scenario: 256 pairs are drawn from proptest's fixed seed, and every two numbers that stand at the same position on both sides of a pair are judged by their written text.
///
/// Expected behavior:
/// - every two are the same text, or `n` and `n.0` in either order;
/// - across the pairs, each of the four writings of a whole number occurs: `n` and `n`, `n` and `n.0`, `n.0` and `n`, `n.0` and `n.0`.
#[test]
fn every_pair_writes_each_whole_number_as_n_or_n_0_on_each_side_on_its_own() {
    let pairs = drawn().unwrap();

    let numbers: Vec<(String, String)> = pairs
        .iter()
        .flat_map(|(one, other)| shared(one, other))
        .filter_map(|(one, other)| match (one, other) {
            (Value::Number(one), Value::Number(other)) => {
                Some((one.to_string(), other.to_string()))
            }
            _ => None,
        })
        .collect();
    for (one, other) in &numbers {
        let twice = |whole: &str, fraction: &str| {
            writing(whole) == Writing::Whole && format!("{whole}.0") == fraction
        };
        assert!(
            one == other || twice(one, other) || twice(other, one),
            "{one} and {other}"
        );
    }
    for each in [
        (Writing::Whole, Writing::Whole),
        (Writing::Whole, Writing::Fraction),
        (Writing::Fraction, Writing::Whole),
        (Writing::Fraction, Writing::Fraction),
    ] {
        assert!(
            numbers
                .iter()
                .any(|(one, other)| (writing(one), writing(other)) == each),
            "{each:?}"
        );
    }
}

/// Every pair writes each object's keys on one side in the reverse order of the other's.
///
/// Scenario: 256 pairs are drawn from proptest's fixed seed, and every two objects that stand at the same position on both sides of a pair are judged by the order of their keys, which the workspace keeps as they were inserted.
///
/// Expected behavior:
/// - every two objects hold their keys in reverse order of each other;
/// - across the pairs, at least one such object holds three keys or more, so that the order is not the same both ways.
#[test]
fn every_pair_writes_each_objects_keys_in_reverse_order_on_the_other_side() {
    let pairs = drawn().unwrap();

    let objects: Vec<_> = pairs
        .iter()
        .flat_map(|(one, other)| shared(one, other))
        .filter_map(|(one, other)| match (one, other) {
            (Value::Object(ones), Value::Object(others)) => Some((ones, others)),
            _ => None,
        })
        .collect();
    for (ones, others) in &objects {
        assert!(
            ones.keys().eq(others.keys().rev()),
            "{ones:?} and {others:?}"
        );
    }
    assert!(objects.iter().any(|(ones, _)| ones.len() >= 3));
}
