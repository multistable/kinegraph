// SPDX-License-Identifier: Apache-2.0
//! The forms of the names that a document and a manifest write of a kind: its name, its
//! namespace and its version (document §2), and an error type (errors §2).

/// Returns whether `text` is 1 to `most` of letters, digits, `_`, `.` and `-`.
fn written(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len())
        && text
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "_.-".contains(character))
}

/// Returns whether `text` is a namespace, or a part of an error type: a lower-case letter and
/// then lower-case letters, digits and `_`.
pub(crate) fn namespace(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase())
        && characters.all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
        })
}

/// Returns whether `name` is written as a kind's name is: a namespace, a dot, and then 1 to 128
/// of letters, digits, `_`, `.` and `-`; or, with no namespace, 1 to 128 of letters, digits,
/// `_` and `-`.
pub(crate) fn kind_name(name: &str) -> bool {
    match name.split_once('.') {
        Some((space, rest)) => namespace(space) && written(rest, 128),
        None => written(name, 128),
    }
}

/// Returns whether `version` is written as a kind's version is: 1 to 64 of letters, digits,
/// `_`, `.` and `-`.
pub(crate) fn kind_version(version: &str) -> bool {
    written(version, 64)
}

/// Returns whether `text` is written as an error type is: two or more parts joined by dots,
/// each a namespace's form (errors §2).
pub(crate) fn error_type(text: &str) -> bool {
    text.contains('.') && text.split('.').all(namespace)
}
