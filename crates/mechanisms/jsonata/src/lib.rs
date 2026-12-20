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
//! The evaluator is the one of `jsonata-core` that walks the tree, over the very tree
//! that the parse gave. Each evaluation reads the wall clock once, as it starts, for
//! `JSONata`'s functions of time: a path calls no function, so no value of one depends
//! on it.

mod bounds;
mod expression;
mod failure;
mod path;
mod refused;
mod tree;
mod value;

pub use bounds::{MOST_CHARACTERS, MOST_DEPTH};
pub use expression::Expression;
pub use failure::{Failure, Refusal, Unread};
pub use path::{Path, Step};
