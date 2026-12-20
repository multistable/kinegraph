// SPDX-License-Identifier: Apache-2.0
//! The checks of predicates: the bounds that a predicate and a pattern are refused past, what each operator says of a subject, of one that is missing, and of two values that are equal, and how the subjects are read.

#[cfg(test)]
mod bounds;
#[cfg(test)]
mod equality;
#[cfg(test)]
mod missing;
#[cfg(test)]
mod operators;
#[cfg(test)]
mod reading;
#[cfg(test)]
mod values;
