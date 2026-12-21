// SPDX-License-Identifier: Apache-2.0
//! Every pair that `lookalikes` gives is of two types, and no two pairs are one.

use std::collections::BTreeSet;

use kinegraph_json_strategies::lookalikes;
use serde_json::Value;

/// Returns the name of `value`'s type in JSON.
fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "text",
        Value::Array(_) => "list",
        Value::Object(_) => "object",
    }
}

/// Each pair is of two types, so the one equality takes neither side for the other, and the ten pairs are ten.
///
/// Scenario: the ten pairs are judged by the types of their two sides, and written out.
///
/// Expected behavior:
/// - the two sides of every pair are of two types;
/// - no pair is written twice, either way round.
#[test]
fn every_pair_is_of_two_types_and_no_two_pairs_are_one() {
    let pairs = lookalikes();
    for (one, other) in &pairs {
        assert_ne!(kind(one), kind(other), "{one} and {other}");
    }
    let written: BTreeSet<_> = pairs
        .iter()
        .map(|(one, other)| {
            let mut sides = [one.to_string(), other.to_string()];
            sides.sort();
            sides
        })
        .collect();
    assert_eq!(written.len(), pairs.len());
}
