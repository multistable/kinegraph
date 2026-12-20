// SPDX-License-Identifier: Apache-2.0
//! `JSONata`, and the paths that it writes, read by one parser and evaluated by one evaluator.
//!
//! A text is parsed once into a tree, and it is refused before anything of it is
//! evaluated where it passes a bound: [`MOST_CHARACTERS`] code points, or [`MOST_DEPTH`]
//! levels of its tree; or where it writes `??` or `?:`, which the parser groups otherwise
//! than `JSONata`'s grammar. A [`Path`] is the expression that is keys and indexes alone, and
//! its [`Step`]s say what it reads. A value is JSON, and what is missing is `None`,
//! never null.
//!
//! An [`Expression`] writes no function, and names none of `JSONata`'s that evaluates a
//! text, reads the clock or draws at random, so the same reads give the same value. What
//! it [`Gives`] is worked out from its tree, form by form, before it is evaluated: a
//! [`Read`] for each place that it reads from, and a [`Function`] for each call of one of
//! `JSONata`'s functions, with what it takes and gives.
//!
//! The evaluator is the one of `jsonata-core` that walks the tree, over the very tree
//! that the parse gave. Each evaluation reads the wall clock once, as it starts, for
//! `JSONata`'s functions of time: no expression names one that reads it, so no value
//! depends on it.

mod bounds;
mod expression;
mod failure;
mod functions;
mod gives;
mod path;
mod refused;
mod tree;
mod value;

pub use bounds::{MOST_CHARACTERS, MOST_DEPTH};
pub use expression::Expression;
pub use failure::{Failure, Refusal, Unread};
pub use functions::{Function, Missing, Parameter, Passed, Type};
pub use gives::{Gives, Read};
pub use path::{Path, Step};
