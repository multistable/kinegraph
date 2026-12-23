// SPDX-License-Identifier: Apache-2.0
//! Predicates: tests of subjects, joined by `and`, `or` and `not`, which give a boolean.
//!
//! A subject is of any type that the caller chooses, such as a path, and the caller reads
//! its value when the predicate is evaluated. A predicate is held to the depth of the
//! [`Bounds`] that its caller gives as it is built, and a [`Pattern`] to their code points
//! and to what builds in their bytes, so neither is ever evaluated past its bound.
//!
//! Values are compared in one way: no value changes its type to be compared, so `true`
//! equals no number and `"1"` equals no number, and `1` equals `1.0`. A subject that is
//! missing is compared as null; [`Test::Exists`] and [`Test::IsNull`] tell the two apart.
//! A subject of any type may be tested: a test that takes a type is false of a subject of
//! another, as an ordering is of a boolean, and the test that negates it is then true, as
//! `NotContains` is of a number. [`equal`] is that one equality of two values, for a
//! caller that compares two values with no predicate.

mod equal;
mod pattern;
mod predicate;
mod refusal;
mod test;

pub use equal::equal;
pub use pattern::Pattern;
pub use predicate::Predicate;
pub use refusal::{Bounds, Refusal};
pub use test::{Comparand, Test};
