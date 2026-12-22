// SPDX-License-Identifier: Apache-2.0
//! The bounds of a predicate and of a pattern, which their caller gives, and why one is
//! refused.

/// The bounds that a predicate and a pattern are held to, which their caller gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// The most levels deep that a predicate may be: a test is 1, and what joins others is
    /// one deeper than the deepest of them.
    pub depth: usize,
    /// The most code points that a pattern may hold.
    pub characters: usize,
    /// The most bytes that a pattern may build to, as the `regex` crate counts what it
    /// builds of one.
    pub built: usize,
}

/// Why a predicate or a pattern is refused, which is always before it is evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The predicate would be deeper than its [`Bounds`] allow.
    Deep,
    /// The pattern holds more code points than its [`Bounds`] allow: it holds `characters`.
    Long {
        /// The code points that the pattern holds.
        characters: usize,
    },
    /// The pattern builds to more bytes than its [`Bounds`] allow: the `regex` crate
    /// stopped building it there.
    Large,
    /// The `regex` crate reads no pattern in the text.
    Unread {
        /// What the `regex` crate says of the text.
        message: String,
    },
}
