// SPDX-License-Identifier: Apache-2.0
//! Predicates: tests of subjects, joined by `and`, `or` and `not`, which give a boolean.
//!
//! A subject is of any type that the caller chooses, such as a path, and the caller reads
//! its value when the predicate is evaluated. A predicate is held to [`MOST_DEPTH`] as it
//! is built, and a [`Pattern`] to [`MOST_CHARACTERS`] code points, so neither is ever
//! evaluated past its bound.
//!
//! Values are compared in one way: no value changes its type to be compared, so `true`
//! equals no number and `"1"` equals no number, and `1` equals `1.0`. A subject that is
//! missing is compared as null; [`Test::Exists`] and [`Test::IsNull`] tell the two apart.
//! A subject of any type may be tested: a test of a type that it does not take is false.

mod equal;
mod pattern;
mod predicate;
mod refusal;
mod test;

pub use pattern::Pattern;
pub use predicate::Predicate;
pub use refusal::{MOST_CHARACTERS, MOST_DEPTH, Refusal};
pub use test::{Comparand, Test};
