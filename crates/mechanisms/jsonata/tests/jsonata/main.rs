// SPDX-License-Identifier: Apache-2.0
//! The checks of `JSONata` and its paths: the bounds that a text is refused past, how deep a tree is counted, what an expression may not name, what it gives and reads, how it compares two values and what it does with one that is missing, which expressions are paths, what a path reads, the signatures of its functions, and where an expression takes a value whole or calls a function at the root.

#[cfg(test)]
use kinegraph_jsonata::Bounds;

#[cfg(test)]
mod bounds;
#[cfg(test)]
mod context;
#[cfg(test)]
mod depth;
#[cfg(test)]
mod equality;
#[cfg(test)]
mod evaluation;
#[cfg(test)]
mod gives;
#[cfg(test)]
mod missing;
#[cfg(test)]
mod nesting;
#[cfg(test)]
mod operators;
#[cfg(test)]
mod paths;
#[cfg(test)]
mod reading;
#[cfg(test)]
mod refused;
#[cfg(test)]
mod signatures;
#[cfg(test)]
mod texts;

/// The bounds that these checks hold a text to: 8,192 code points, and a tree 64 deep.
#[cfg(test)]
const BOUNDS: Bounds = Bounds {
    characters: 8_192,
    depth: 64,
};
