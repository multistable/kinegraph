// SPDX-License-Identifier: Apache-2.0
//! A value's bound (bounds §1): its two numbers, stated once, for each point at which a value enters (types §2.5) and for a label's text.

/// The most bytes that a value takes, counted in its canonical form (bounds §1).
pub const VALUE_MOST_BYTES: usize = 1_048_576;

/// The deepest that a value nests, an object or a list being one deeper than the deepest value that it holds (bounds §1).
pub const VALUE_DEEPEST: usize = 128;
