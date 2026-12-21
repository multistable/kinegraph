// SPDX-License-Identifier: Apache-2.0
//! The names of what a principal holds outside kinegraph, read from a text: a secret's and a connection's.

use kinegraph_access::{ConnectionName, NotAConnectionName, NotASecretName, SecretName, Space};

use crate::connection_texts::{admitted, refused};
use crate::space_texts::{ADMITTED, REFUSED};

/// A secret's name is read as a space's name is, over the same texts.
///
/// Scenario: each admitted and each refused text of `space_texts.rs` is read as a secret's name and as a space's.
///
/// Expected behavior:
/// - each admitted text is a secret's name, kept as it was written, and a space's;
/// - each refused text is neither, the name of 64 characters among them.
#[test]
fn a_secret_is_named_as_a_space_is() {
    for text in ADMITTED {
        let name = text.parse::<SecretName>();
        assert_eq!(
            name.map(|name| name.as_str().to_owned()),
            Ok(text.to_owned())
        );
        assert!(text.parse::<Space>().is_ok(), "{text:?}");
    }
    for text in REFUSED {
        assert_eq!(text.parse::<SecretName>(), Err(NotASecretName), "{text:?}");
        assert!(text.parse::<Space>().is_err(), "{text:?}");
    }
}

/// A connection's name is any text of 1 to 128 characters, counted as code points.
///
/// Scenario: each admitted and each refused text of `connection_texts.rs` is read as a connection's name, 128 and 129 characters of two bytes each among them.
///
/// Expected behavior:
/// - each admitted text is a connection's name, kept as it was written;
/// - each refused text is none.
#[test]
fn a_connection_is_named_by_one_to_128_characters() {
    for text in admitted() {
        let name = text.parse::<ConnectionName>();
        assert_eq!(name.map(|name| name.as_str().to_owned()), Ok(text.clone()));
    }
    for text in refused() {
        assert_eq!(
            text.parse::<ConnectionName>(),
            Err(NotAConnectionName),
            "{text:?}"
        );
    }
}
