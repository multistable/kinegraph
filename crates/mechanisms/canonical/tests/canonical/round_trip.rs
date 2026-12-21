// SPDX-License-Identifier: Apache-2.0
//! The canonical form of a canonical form is itself: a form read back is written the same.

use json_strategies::values;
use kinegraph_canonical::canonical;
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use serde_json::Value;

/// A canonical form, read back, is written as the same bytes.
///
/// Scenario: 256 generated values are each written, the form is read back by `serde_json`, and what was read is written again.
///
/// Expected behavior:
/// - each form is JSON that `serde_json` reads;
/// - the second writing is the first, byte for byte.
#[test]
fn a_canonical_form_read_back_is_written_the_same() {
    TestRunner::default()
        .run(&values(), |value| {
            let once = canonical(&value).unwrap();
            let read: Value = serde_json::from_slice(&once).unwrap();
            prop_assert_eq!(canonical(&read).unwrap(), once);
            Ok(())
        })
        .unwrap();
}
