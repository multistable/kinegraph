// SPDX-License-Identifier: Apache-2.0
//! The bounds of an expression, of a predicate and of a pattern, as bounds §2 states each: one home, which the schemas and the check read.
//!
//! Beside them, the most characters of a node's label, the bounds of a held firing's window, `hold_seconds`, and the window where it is left out, the least of a retry's `first_seconds` and of its `factor`, and what a retry's other fields and `timeout_seconds` take where they are left out, as document §2 states each: the schema of a node reads the label's bound, and the schema of a `retry`, a node's or a manifest's, reads the window's and the two leasts. What follows the last failed attempt where `exhausted` is left out stands on its type, [`Exhausted::LEFT_OUT`](crate::Exhausted::LEFT_OUT).
//!
//! And the bounds of a wait's `duration_seconds`, as kinds §4 states them. No schema reads them: the check reads a wait's configuration.

/// The most characters, each a Unicode code point, that an expression may hold: "An expression is at most 8,192 characters" (bounds §2).
pub const MOST_EXPRESSION_CHARACTERS: usize = 8_192;

/// The most levels deep that an expression's tree may be, the whole expression being 1: "its tree is at most 64 deep" (bounds §2).
pub const MOST_EXPRESSION_DEPTH: usize = 64;

/// The most levels deep that a predicate may be, counted through the predicates that it joins: "A predicate is at most 64 deep" (bounds §2).
pub const MOST_PREDICATE_DEPTH: usize = 64;

/// The most characters, each a Unicode code point, that a pattern may hold: "a predicate's pattern is at most 8,192 characters" (bounds §2).
pub const MOST_PATTERN_CHARACTERS: usize = 8_192;

/// The most bytes that a pattern may build to, as the `regex` crate counts what it builds of a pattern: it "builds to at most 10,485,760 bytes" (bounds §2).
pub const MOST_PATTERN_BUILT: usize = 10_485_760;

/// The most characters, each a Unicode code point, that a node's label may hold: a label is "a short name for people, of 120 characters at most" (document §2).
pub const MOST_LABEL_CHARACTERS: usize = 120;

/// The fewest seconds that a held firing's window may be: `hold_seconds` is "an integer of seconds from 60 to 2,592,000" (document §2).
pub const LEAST_HOLD_SECONDS: u32 = 60;

/// The most seconds that a held firing's window may be, which is 30 days: `hold_seconds` is "an integer of seconds from 60 to 2,592,000" (document §2).
pub const MOST_HOLD_SECONDS: u32 = 2_592_000;

/// The fewest seconds of the wait before the second attempt: `first_seconds` is "a number of seconds of 0 or more" (document §2).
pub const LEAST_FIRST_SECONDS: f64 = 0.0;

/// The least that each later wait may be multiplied by: `factor` is "a number of 1 or more" (document §2).
pub const LEAST_FACTOR: f64 = 1.0;

/// The seconds of a held firing's window where both the node and its kind's manifest leave `hold_seconds` out, which is three days: "259,200" (document §2).
pub const HOLD_SECONDS_LEFT_OUT: u32 = 259_200;

/// The fewest seconds that a wait may last: `duration_seconds` says "how long to wait, in whole seconds, from 1 to 2,592,000, which is 30 days" (kinds §4).
pub const LEAST_WAIT_SECONDS: u32 = 1;

/// The most seconds that a wait may last, which is 30 days: `duration_seconds` says "how long to wait, in whole seconds, from 1 to 2,592,000, which is 30 days" (kinds §4).
pub const MOST_WAIT_SECONDS: u32 = 2_592_000;

/// The attempts that a node's work gets where both the node and its kind's manifest leave `attempts` out: "3" (document §2).
pub const ATTEMPTS_LEFT_OUT: u32 = 3;

/// The seconds of the wait before the second attempt where both leave `first_seconds` out: "1" (document §2).
pub const FIRST_SECONDS_LEFT_OUT: f64 = 1.0;

/// What each later wait is multiplied by where both leave `factor` out: "2" (document §2).
pub const FACTOR_LEFT_OUT: f64 = 2.0;

/// The seconds that one attempt may take where both the node and its manifest leave `timeout_seconds` out: it "is 60 where the node and its manifest both leave it out" (document §2).
pub const TIMEOUT_SECONDS_LEFT_OUT: u32 = 60;
