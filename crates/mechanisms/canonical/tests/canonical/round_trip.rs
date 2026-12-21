// SPDX-License-Identifier: Apache-2.0
//! The canonical form of a canonical form is itself: a form read back is written the same.

use kinegraph_canonical::canonical;
use proptest::collection::vec;
use proptest::num::f64::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::prop_assert_eq;
use proptest::test_runner::{Config, TestRunner};
use serde_json::{Map, Value};

/// Returns a runner of 256 cases that writes no file of the cases that failed.
fn runner() -> TestRunner {
    TestRunner::new(Config {
        failure_persistence: None,
        ..Config::default()
    })
}

/// Returns values nested three deep: any finite double, any 64-bit integer, texts and keys of any characters, and objects whose keys stand in no order.
fn values() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        (POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO).prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        any::<u64>().prop_map(Value::from),
        "(?s).{0,6}".prop_map(Value::String),
    ];
    leaf.prop_recursive(3, 32, 4, |inner| {
        prop_oneof![
            vec(inner.clone(), 0..4).prop_map(Value::Array),
            vec(("(?s).{0,4}", inner), 0..4)
                .prop_map(|fields| Value::Object(fields.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

/// A canonical form, read back, is written as the same bytes.
///
/// Scenario: 256 generated values are each written, the form is read back by `serde_json`, and what was read is written again.
///
/// Expected behavior:
/// - each form is JSON that `serde_json` reads;
/// - the second writing is the first, byte for byte.
#[test]
fn a_canonical_form_read_back_is_written_the_same() {
    runner()
        .run(&values(), |value| {
            let once = canonical(&value).unwrap();
            let read: Value = serde_json::from_slice(&once).unwrap();
            prop_assert_eq!(canonical(&read).unwrap(), once);
            Ok(())
        })
        .unwrap();
}
