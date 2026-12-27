// SPDX-License-Identifier: Apache-2.0
//! A start's key, as a server reads it from a start's body, against starts §3.

use kinegraph_runs::StartKey;
use serde_json::{Value, json};

use crate::literals::read;

/// A start's key is read as its text where it holds a character, and an empty one is refused.
///
/// Scenario: the texts `order-42` and a key of 100,000 characters, the empty text and a number are read as a start's key.
///
/// Expected behavior:
/// - the two texts are read, each as written: nothing bounds a key but a body's bound (starts §3);
/// - the empty text and the number are refused.
#[test]
fn a_start_s_key_is_a_text_of_a_character_at_least() {
    let long = "k".repeat(100_000);
    for key in ["order-42", long.as_str()] {
        assert_eq!(
            read::<StartKey>(&json!(key)).as_ref().map(StartKey::as_str),
            Some(key)
        );
    }
    for refused in [json!(""), json!(42), Value::Null] {
        assert_eq!(read::<StartKey>(&refused), None, "{refused}");
    }
}
