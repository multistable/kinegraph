// SPDX-License-Identifier: Apache-2.0
//! A space's name, a secret's and a connection's, read back from JSON through the reader that makes them.

use kinegraph_access::{ConnectionName, SecretName, Space};
use serde_json::{Value, json};

use crate::connection_texts::{admitted, refused};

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

/// A connection's name is read from JSON through the reader that makes it, so it reads what that reader takes and refuses what it refuses.
///
/// Scenario: each admitted and each refused text of `connection_texts.rs` is read from JSON as a connection's name, 128 and 129 characters of two bytes each among them.
///
/// Expected behavior:
/// - each admitted text is read, and holds the text as it was written;
/// - each refused text is refused.
#[test]
fn a_connection_is_read_as_its_reader_reads_it() {
    for text in admitted() {
        let name = read::<ConnectionName>(json!(text));
        assert_eq!(
            name.as_ref().map(ConnectionName::as_str),
            Some(text.as_str())
        );
    }
    for text in refused() {
        assert!(read::<ConnectionName>(json!(text)).is_none(), "{text:?}");
    }
}
