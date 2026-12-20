// SPDX-License-Identifier: Apache-2.0
//! The tests of predicates: the bounds that a predicate and a pattern are refused past, what each test says of a subject, of one that is missing, and of two values that are equal, and how the subjects are read.

#[cfg(test)]
mod bounds;
#[cfg(test)]
mod equality;
#[cfg(test)]
mod missing;
#[cfg(test)]
mod reading;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod values;
