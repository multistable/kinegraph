// SPDX-License-Identifier: Apache-2.0
//! Why a text is refused, and why an evaluation gives no value.

use std::ops::Range;

/// Why a text is refused, which is always before anything of it is evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The text holds more code points than its [`Bounds`](crate::Bounds) allow: it holds
    /// `characters`.
    Long {
        /// The code points that the text holds.
        characters: usize,
    },
    /// The tree is deeper than its [`Bounds`](crate::Bounds) allow.
    Deep,
    /// `JSONata` reads no expression in the text.
    Unread(Unread),
    /// The expression writes a function, with `function` or `λ`.
    WritesFunction,
    /// The expression calls a function with `?` for an argument, which makes a function.
    AppliesInPart,
    /// The expression names a function of `JSONata`'s that it may not: one that evaluates
    /// a text, reads the clock or draws at random, or `$toMillis` where it is not called
    /// with one argument alone, written between its parentheses, or stands in the right
    /// operand of a `~>`.
    NamesFunction {
        /// The function's name, with its `$`.
        name: String,
    },
    /// The expression writes an operator that it may not: `??` or `?:`, which
    /// `jsonata-core` groups otherwise than `JSONata`'s grammar does, so that one text
    /// would give two values. A condition in parentheses says what either would:
    /// `($exists(a) ? a : b)` for `a ?? b`, and `(a ? a : b)` for `a ?: b`.
    WritesOperator {
        /// The operator, as it is written.
        operator: String,
    },
    /// The text is an expression, and no path: a path is one key or more, each with
    /// indexes or none, and nothing else.
    NoPath,
}

/// What `JSONata` says of a text in which it reads no expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unread {
    /// `JSONata`'s code for what it found, such as `S0213`, where it gives one.
    pub code: Option<String>,
    /// The code points of the text at which `JSONata` stopped, where it says; none where what
    /// it says is of the whole text, or where the refusal has no place, as a `:=` of no name,
    /// which is found on the tree, and the tree carries no place.
    pub at: Option<Range<usize>>,
}

/// Why an evaluation gives no value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// `JSONata` stopped, as where a function is given a value that it cannot take.
    Stopped {
        /// `JSONata`'s code for why, such as `T2001`, where it gives one.
        code: Option<String>,
        /// What `JSONata` says of why.
        message: String,
    },
    /// The value is a function, or holds one, which JSON cannot hold.
    Function,
    /// The value is a number that is not finite, or holds one, which JSON cannot hold.
    NotFinite,
}
