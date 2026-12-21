// SPDX-License-Identifier: Apache-2.0
//! A space's name and a secret's, read back from JSON through the reader that makes them.

use kinegraph_access::{SecretName, Space};
use serde_json::{Value, json};

/// Returns `value` read as `T`, or none where it is refused.
fn read<T: serde::de::DeserializeOwned>(value: Value) -> Option<T> {
    serde_json::from_value(value).ok()
}

/// A space's name and a secret's are read back as they are written.
///
/// Scenario: the texts `team-a_2` and `shop_key` are read from JSON, as a space's name and as a secret's.
///
/// Expected behavior:
/// - each is read, and holds the text as it was written.
#[test]
fn a_name_is_read_back_as_it_is_written() {
    let space = read::<Space>(json!("team-a_2"));
    let secret = read::<SecretName>(json!("shop_key"));
    assert_eq!(space.as_ref().map(Space::as_str), Some("team-a_2"));
    assert_eq!(secret.as_ref().map(SecretName::as_str), Some("shop_key"));
}

/// A text that the reader of a space's name refuses is refused as JSON too, as a space's name and as a secret's.
///
/// Scenario: `Team`, `a--b` and a text of 64 characters are read from JSON as a space's name and as a secret's.
///
/// Expected behavior:
/// - each is refused, as each of the two.
#[test]
fn a_text_that_the_reader_refuses_is_refused_as_json() {
    for text in ["Team", "a--b", &"a".repeat(64)] {
        assert!(read::<Space>(json!(text)).is_none(), "{text:?} as a space");
        assert!(
            read::<SecretName>(json!(text)).is_none(),
            "{text:?} as a secret"
        );
    }
}
