// SPDX-License-Identifier: Apache-2.0
//! The tree: the leaves of a build, in their order (command line §8).
//!
//! Written again from `Tree` in `src/command/mod.rs` of the crate `munus-cli` of <https://github.com/multistable/munus> at 5788f814411d9ab7c18b1f502f3bcaed481468a1, as `ORIGIN.md` says.
//!
//! A path is found by its words, and the tree knows its longest path, so that a search for the path that an invocation's words spell is bounded by the tree and not by the words.

use output::LeafDescription;

/// The leaves of a build, in their order.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// Each leaf, in the order of the tree.
    leaves: Vec<LeafDescription>,
    /// How many words the longest path holds.
    longest: usize,
}

impl Tree {
    /// Returns the tree of `leaves`, in their order.
    #[must_use]
    pub fn new(leaves: Vec<LeafDescription>) -> Self {
        let longest = (leaves.iter())
            .map(|leaf| leaf.leaf().path.split(' ').count())
            .max()
            .unwrap_or(0);
        Self { leaves, longest }
    }

    /// Returns each leaf, in the order of the tree.
    #[must_use]
    pub fn leaves(&self) -> &[LeafDescription] {
        &self.leaves
    }

    /// Returns the leaf whose path is `path`, where there is one.
    #[must_use]
    pub fn leaf(&self, path: &str) -> Option<&LeafDescription> {
        (self.leaves.iter()).find(|leaf| leaf.leaf().path == path)
    }

    /// Returns how many words the longest path holds.
    pub(crate) const fn longest(&self) -> usize {
        self.longest
    }

    /// Returns whether `words` are the first words of a path, and not all of it.
    pub(crate) fn opens(&self, words: &[&str]) -> bool {
        self.leaves.iter().any(|leaf| {
            let path: Vec<&str> = leaf.leaf().path.split(' ').collect();
            path.len() > words.len() && path.iter().zip(words).all(|(word, given)| word == given)
        })
    }
}
