// SPDX-License-Identifier: Apache-2.0
//! One step of a pointer: a key or an index, as it is built, and the RFC's reading of a step's text as an index.

/// One step of a pointer, as it is built: the member of an object by its key, or the item of a list by its index.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Step {
    /// The member `key` of an object.
    Key(String),
    /// The item at this index, from 0, of a list.
    Index(usize),
}

/// Returns the index that the step `step` writes, as RFC 6901 writes one, or none.
///
/// An index is `0`, or digits that start with another than `0`: no sign, and no leading zero. `-`, which the RFC names for the item past the end of a list, is no index, and nor is one that `usize` cannot hold.
///
/// # Examples
///
/// ```
/// use kinegraph_pointer::array_index;
///
/// assert_eq!(array_index("0"), Some(0));
/// assert_eq!(array_index("12"), Some(12));
/// assert_eq!(array_index("01"), None);
/// assert_eq!(array_index("+1"), None);
/// assert_eq!(array_index("-"), None);
/// ```
#[must_use]
pub fn array_index(step: &str) -> Option<usize> {
    let digits = step.bytes().all(|byte| byte.is_ascii_digit());
    if digits && (step == "0" || !step.starts_with('0')) {
        step.parse().ok()
    } else {
        None
    }
}
