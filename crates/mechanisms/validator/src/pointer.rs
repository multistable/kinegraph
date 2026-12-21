// SPDX-License-Identifier: Apache-2.0
//! Pointers (RFC 6901): the root, one read from the package's path text, one a step below
//! another, and the one order in which two are compared. Every pointer that the crate gives is
//! made here.

use std::cmp::Ordering;

/// One step of a pointer as it is compared: an index of a list, by its number, comes before a
/// key, which is compared by its text.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    /// A step that is written as a whole number with no leading zero.
    Index(u64),
    /// Any other step, with `~1` and `~0` read back as `/` and `~`.
    Key(String),
}

/// Returns the step that `token` writes.
fn step(token: &str) -> Step {
    match token.parse::<u64>() {
        Ok(number) if number.to_string() == token => Step::Index(number),
        Ok(_) | Err(_) => Step::Key(token.replace("~1", "/").replace("~0", "~")),
    }
}

/// Returns the steps of `pointer`, from the whole value down.
fn steps(pointer: &str) -> Vec<Step> {
    pointer.split('/').skip(1).map(step).collect()
}

/// Compares two pointers step by step, so that a pointer comes before every pointer below it.
pub(crate) fn compare(one: &str, other: &str) -> Ordering {
    steps(one).cmp(&steps(other))
}

/// Returns the pointer to the whole value, or to the whole schema.
pub(crate) const fn root() -> String {
    String::new()
}

/// Returns the pointer that the package's path text writes, which is a pointer as RFC 6901
/// writes one.
pub(crate) fn from_path(text: &str) -> String {
    text.to_owned()
}

/// Returns `pointer` with the key `key` added as one more step.
pub(crate) fn below(pointer: &str, key: &str) -> String {
    format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"))
}
