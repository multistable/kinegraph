// SPDX-License-Identifier: Apache-2.0
//! The bounds of a predicate and of a pattern, and why one is refused.

/// The most levels deep that a predicate may be: a test is 1, and what joins others is
/// one deeper than the deepest of them.
pub const MOST_DEPTH: usize = 64;

/// The most code points that a pattern may hold.
pub const MOST_CHARACTERS: usize = 8_192;

/// The most bytes that a pattern may build to, as the `regex` crate counts what it builds
/// of one.
pub const MOST_BUILT: usize = 10_485_760;

/// Why a predicate or a pattern is refused, which is always before it is evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The predicate would be deeper than [`MOST_DEPTH`].
    Deep,
    /// The pattern holds more than [`MOST_CHARACTERS`] code points: it holds `characters`.
    Long {
        /// The code points that the pattern holds.
        characters: usize,
    },
    /// The pattern builds to more than [`MOST_BUILT`] bytes: the `regex` crate stopped
    /// building it there.
    Large,
    /// The `regex` crate reads no pattern in the text.
    Unread {
        /// What the `regex` crate says of the text.
        message: String,
    },
}
