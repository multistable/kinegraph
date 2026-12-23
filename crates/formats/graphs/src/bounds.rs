// SPDX-License-Identifier: Apache-2.0
//! The bounds of an expression, of a predicate and of a pattern, as bounds §2 states each: one home, which the schemas, the check and the machine read.
//!
//! Beside them, the bounds of a held firing's window, `hold_seconds`, and the window where it is left out, as document §2 states the three: the schema of a `retry`, a node's or a manifest's, reads the bounds.

/// The most characters, each a Unicode code point, that an expression may hold: "An expression is at most 8,192 characters" (bounds §2). A guard in CEL is held to it too.
pub const MOST_EXPRESSION_CHARACTERS: usize = 8_192;

/// The most levels deep that an expression's tree may be, the whole expression being 1: "its tree is at most 64 deep" (bounds §2). A guard in CEL is held to it too.
pub const MOST_EXPRESSION_DEPTH: usize = 64;

/// The most levels deep that a predicate may be, counted through the predicates that it joins: "A predicate is at most 64 deep" (bounds §2).
pub const MOST_PREDICATE_DEPTH: usize = 64;

/// The most characters, each a Unicode code point, that a pattern may hold: "a pattern is at most 8,192 characters" (bounds §2).
pub const MOST_PATTERN_CHARACTERS: usize = 8_192;

/// The most bytes that a pattern may build to, as the `regex` crate counts what it builds of a pattern: it "builds to at most 10,485,760 bytes" (bounds §2).
pub const MOST_PATTERN_BUILT: usize = 10_485_760;

/// The fewest seconds that a held firing's window may be: `hold_seconds` is "an integer of seconds from 60 to 2,592,000" (document §2).
pub const LEAST_HOLD_SECONDS: u32 = 60;

/// The most seconds that a held firing's window may be, which is 30 days: `hold_seconds` is "an integer of seconds from 60 to 2,592,000" (document §2).
pub const MOST_HOLD_SECONDS: u32 = 2_592_000;

/// The seconds of a held firing's window where both the node and its kind's manifest leave `hold_seconds` out, which is three days: "259,200" (document §2).
pub const HOLD_SECONDS_LEFT_OUT: u32 = 259_200;
