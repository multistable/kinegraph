// SPDX-License-Identifier: Apache-2.0
//! The pairs that `twins` gives differ where it says they do: a whole number written as a whole number on one side and as a fraction on the other, and an object's keys in another order.

use kinegraph_json_strategies::twins;
use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::{Reason, TestRunner};
use serde_json::Value;

/// The number of pairs that each test draws.
const DRAWN: usize = 256;

/// Returns the first pairs that `twins` gives from proptest's fixed seed, the same on every run, or the reason it gave none.
fn drawn() -> Result<Vec<(Value, Value)>, Reason> {
    let mut runner = TestRunner::deterministic();
    let twins = twins();
    (0..DRAWN)
        .map(|_| twins.new_tree(&mut runner).map(|tree| tree.current()))
        .collect()
}

/// Returns whether `found` holds of the two values, or of two items or fields at the same position in both: the same index of two lists, or the same key of two objects.
fn anywhere(one: &Value, other: &Value, found: fn(&Value, &Value) -> bool) -> bool {
    found(one, other)
        || match (one, other) {
            (Value::Array(ones), Value::Array(others)) => ones
                .iter()
                .zip(others)
                .any(|(one, other)| anywhere(one, other, found)),
            (Value::Object(ones), Value::Object(others)) => ones.iter().any(|(key, one)| {
                others
                    .get(key)
                    .is_some_and(|other| anywhere(one, other, found))
            }),
            _ => false,
        }
}

/// Returns whether the two values are one number, written as a whole number on one side and with the fraction `.0` on the other.
fn written_two_ways(one: &Value, other: &Value) -> bool {
    let (Value::Number(one), Value::Number(other)) = (one, other) else {
        return false;
    };
    let (one, other) = (one.to_string(), other.to_string());
    format!("{one}.0") == other || format!("{other}.0") == one
}

/// Returns whether the two values are objects with the same keys, written in another order.
fn keys_reordered(one: &Value, other: &Value) -> bool {
    let (Value::Object(ones), Value::Object(others)) = (one, other) else {
        return false;
    };
    ones.len() == others.len()
        && ones.keys().all(|key| others.contains_key(key))
        && !ones.keys().eq(others.keys())
}

/// Some pairs write one whole number as a whole number on one side and as a fraction on the other.
///
/// Scenario: 256 pairs are drawn from proptest's fixed seed, and each is walked to the numbers that stand at the same position on both sides; each number is judged by its written text.
///
/// Expected behavior:
/// - at least one pair holds a number written as `n` on one side and as `n.0` on the other.
#[test]
fn some_pairs_write_a_whole_number_as_a_whole_number_on_one_side_and_a_fraction_on_the_other() {
    let pairs = drawn().unwrap();

    assert!(
        pairs
            .iter()
            .any(|(one, other)| anywhere(one, other, written_two_ways))
    );
}

/// Some pairs write an object's keys in one order on one side and in another on the other.
///
/// Scenario: 256 pairs are drawn from proptest's fixed seed, and each is walked to the objects that stand at the same position on both sides; each object is judged by the order of its keys, which the workspace keeps as they were inserted.
///
/// Expected behavior:
/// - at least one pair holds an object whose keys are the same on both sides and stand in another order.
#[test]
fn some_pairs_write_an_objects_keys_in_another_order_on_each_side() {
    let pairs = drawn().unwrap();

    assert!(
        pairs
            .iter()
            .any(|(one, other)| anywhere(one, other, keys_reordered))
    );
}
