// SPDX-License-Identifier: Apache-2.0
//! The texts that are a connection's name, and those that are not (providers §3). The parser's tests and the schema's read the same two lists, so that the two count alike.

/// Texts that are a connection's name: one character, one with a space and capitals, and 128 characters, the most, once of one byte each and once of two.
pub(crate) fn admitted() -> Vec<String> {
    vec![
        "a".to_owned(),
        "Shop EU".to_owned(),
        "x".repeat(128),
        "é".repeat(128),
    ]
}

/// Texts that are no connection's name: an empty one, and 129 characters, once of one byte each and once of two.
pub(crate) fn refused() -> Vec<String> {
    vec![String::new(), "x".repeat(129), "é".repeat(129)]
}
