// SPDX-License-Identifier: Apache-2.0
//! The texts that the checks build: an inner text within pairs of others, and lists of lists of a known depth.

/// Returns `inner` within `times` pairs of `open` and `close`.
pub(crate) fn within(open: &str, inner: &str, close: &str, times: usize) -> String {
    format!("{}{inner}{}", open.repeat(times), close.repeat(times))
}

/// Returns an expression `depth` deep: lists within lists, around `1`.
pub(crate) fn lists(depth: usize) -> String {
    within("[", "1", "]", depth - 1)
}
