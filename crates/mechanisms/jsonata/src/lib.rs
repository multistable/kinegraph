// SPDX-License-Identifier: Apache-2.0
//! `JSONata`, and the paths that it writes, read by one parser and evaluated by one evaluator.
//!
//! A text is parsed once into a tree, and it is refused before anything of it is
//! evaluated where it passes one of the [`Bounds`] that its caller gives, of its code
//! points or of the levels of its tree; where a `:=` binds no `$name`, which `JSONata`'s
//! parser refuses and `jsonata-core`'s reads, or binds `$$` or a name with `[]`, which
//! `JSONata` reads and `jsonata-core` cannot bind, each with `S0212`; or where it writes `??` or `?:`, which the
//! parser groups otherwise than `JSONata`'s grammar. A [`Path`] is the expression that is
//! keys and indexes alone, and its [`Step`]s say what it reads; it never fails as it is
//! read over a value of JSON. A value is JSON, and what is missing is `None`, never null.
//!
//! An [`Expression`] writes no function, and names none of `JSONata`'s that evaluates a
//! text, reads the clock or draws at random, so the same reads give the same value. What
//! it [`Gives`] is worked out from its tree, form by form, before it is evaluated, with a
//! [`Read`] for each place that it may read from. It tells each place where it takes a
//! value [`Whole`], and not by a key, and each [`Call`] at the root, with its function's
//! [`Signature`] where it is one of `JSONata`'s, stated once and held to the evaluator, by
//! which a call [`TakesContext`] for its first argument or not: the root that such a call
//! takes is told by the call alone, and by no read.
//!
//! The evaluator is the one of `jsonata-core` that walks the tree, over the very tree
//! that the parse gave. Each evaluation reads the wall clock once, as it starts, for
//! `JSONata`'s functions of time: no expression names one that reads it, so no value
//! depends on it.

mod bounds;
mod builtins;
mod context;
mod expression;
mod failure;
mod gives;
mod path;
mod read;
mod refused;
mod signature;
mod tree;
mod value;

pub use bounds::Bounds;
pub use context::{Call, Function, Whole};
pub use expression::Expression;
pub use failure::{Failure, Refusal, Unread};
pub use gives::Gives;
pub use path::{Path, Step};
pub use read::Read;
pub use signature::{Parameter, Signature, TakesContext, Type, Types};
