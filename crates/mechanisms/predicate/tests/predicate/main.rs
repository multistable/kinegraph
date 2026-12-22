// SPDX-License-Identifier: Apache-2.0
//! The checks of predicates: which predicates are equal, the bounds that a predicate and a pattern are refused past, what each operator says of a subject, of one that is missing, and of two values that are equal, and how the subjects are read.

#[cfg(test)]
use kinegraph_predicate::Bounds;

#[cfg(test)]
mod alike;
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

/// The bounds that these checks hold a predicate and a pattern to: a predicate 64 deep, and a
/// pattern of 8,192 code points that builds to 10,485,760 bytes.
#[cfg(test)]
const BOUNDS: Bounds = Bounds {
    depth: 64,
    characters: 8_192,
    built: 10_485_760,
};
