// SPDX-License-Identifier: Apache-2.0
//! The tree: the leaves of a build, in their order and in their groups, and the sentence of each first word that is no leaf's path (command line §8).
//!
//! Written again from `Tree` in `src/command/mod.rs` of the crate `munus-cli` of <https://github.com/multistable/munus> at 5788f814411d9ab7c18b1f502f3bcaed481468a1, as `ORIGIN.md` says.
//!
//! A path is found by its words, and the tree knows its longest path, so that a search for the path that an invocation's words spell is bounded by the tree and not by the words. A tree is made only where it is one that the listing can list: no path is given to two leaves, since a path names its leaf (command line §5, §7, §8); no path is the first words of another, so that every leaf is listed under its first words (command line §8); the leaves of a first word stand in one group, so that the listing names each first word once (command line §8); and each first word that is no leaf's path has its sentence, which the listing gives it (command line §7, §8).

use output::LeafDescription;

/// The leaves of a build, in their order and in their groups.
#[derive(Clone, Debug, PartialEq)]
pub struct Tree {
    /// Each leaf, in the order of the tree.
    leaves: Vec<LeafDescription>,
    /// How many leaves each group holds, in the order of the groups: the leaves of each stand together, in the order of the tree.
    groups: Vec<usize>,
    /// Each first word that is no leaf's path, with its sentence, in the order of the tree.
    sentences: Vec<(String, String)>,
    /// How many words the longest path holds.
    longest: usize,
}

/// Why a tree is not made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotATree {
    /// The path is given to two leaves.
    TwoLeaves(String),
    /// The path is the first words of another.
    Opens(String),
    /// The first word's leaves stand in two groups.
    Parted(String),
    /// The first word, which is no leaf's path, has no sentence of its own.
    Unsaid(String),
}

impl std::fmt::Display for NotATree {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TwoLeaves(path) => write!(formatter, "the path `{path}` is given to two leaves"),
            Self::Opens(path) => write!(
                formatter,
                "the path `{path}` is the first words of another, which the listing would not list"
            ),
            Self::Parted(word) => write!(
                formatter,
                "the leaves of the first word `{word}` stand in two groups, which the listing would name it in twice"
            ),
            Self::Unsaid(word) => write!(
                formatter,
                "the first word `{word}` is no leaf's path, and has no sentence of its own"
            ),
        }
    }
}

impl std::error::Error for NotATree {}

impl Tree {
    /// Returns the tree of `groups`, each of its leaves in their order, the groups in theirs, with the sentence that `sentences` gives each first word of its paths that is no leaf's path, and no other of `sentences`.
    ///
    /// # Errors
    ///
    /// Where a leaf makes no tree:
    /// - [`NotATree::TwoLeaves`] of its path, where it is an earlier leaf's;
    /// - [`NotATree::Opens`] of its path, where it is the first words of another's;
    /// - [`NotATree::Parted`] of its first word, where it is that of a leaf in another group;
    /// - [`NotATree::Unsaid`] of its first word, where it is no leaf's path and has no sentence in `sentences`.
    ///
    /// Of a tree that holds more than one of these, which one is named is not stated.
    pub fn new(
        groups: Vec<Vec<LeafDescription>>,
        sentences: &[(&str, &str)],
    ) -> Result<Self, NotATree> {
        let sizes = groups.iter().map(Vec::len).collect();
        let placed: Vec<(usize, &str)> = (groups.iter().enumerate())
            .flat_map(|(group, leaves)| {
                (leaves.iter()).map(move |leaf| (group, leaf.leaf().path.as_str()))
            })
            .collect();
        for (at, (group, path)) in placed.iter().enumerate() {
            let words: Vec<&str> = path.split(' ').collect();
            let earlier = placed.get(..at).unwrap_or_default();
            if earlier.iter().any(|(_, other)| other == path) {
                return Err(NotATree::TwoLeaves((*path).to_owned()));
            }
            if (placed.iter()).any(|(_, other)| opens_path(other, &words)) {
                return Err(NotATree::Opens((*path).to_owned()));
            }
            let first = first_word(path);
            let parted = (placed.iter())
                .any(|(elsewhere, other)| elsewhere != group && first_word(other) == first);
            if parted {
                return Err(NotATree::Parted(first.to_owned()));
            }
        }
        let leaves: Vec<LeafDescription> = groups.into_iter().flatten().collect();
        let longest = (leaves.iter())
            .map(|leaf| leaf.leaf().path.split(' ').count())
            .max()
            .unwrap_or(0);
        let mut said = Vec::new();
        for leaf in &leaves {
            let path = leaf.leaf().path.as_str();
            let first = first_word(path);
            let whole = leaves.iter().any(|other| other.leaf().path == first);
            if whole || said.iter().any(|(word, _)| word == first) {
                continue;
            }
            let sentence = (sentences.iter())
                .find_map(|(word, sentence)| (*word == first).then_some(*sentence));
            let sentence = sentence.ok_or_else(|| NotATree::Unsaid(first.to_owned()))?;
            said.push((first.to_owned(), sentence.to_owned()));
        }
        Ok(Self {
            leaves,
            groups: sizes,
            sentences: said,
            longest,
        })
    }

    /// Returns each leaf, in the order of the tree.
    #[must_use]
    pub fn leaves(&self) -> &[LeafDescription] {
        &self.leaves
    }

    /// Returns each group's leaves, in the order of the groups.
    pub(crate) fn groups(&self) -> impl Iterator<Item = &[LeafDescription]> {
        let mut rest = self.leaves.as_slice();
        self.groups.iter().map(move |size| {
            let (group, after) = rest.split_at(*size.min(&rest.len()));
            rest = after;
            group
        })
    }

    /// Returns the sentence of `word`, a first word that is no leaf's path, where it is one.
    pub(crate) fn sentence(&self, word: &str) -> Option<&str> {
        (self.sentences.iter())
            .find_map(|(first, sentence)| (first == word).then_some(sentence.as_str()))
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
        self.opening(words).is_some()
    }

    /// Returns `words` as the tree writes them, one space apart, where they are the first words of a path, and not all of it.
    pub(crate) fn opening(&self, words: &[&str]) -> Option<&str> {
        self.leaves.iter().find_map(|leaf| {
            let path = leaf.leaf().path.as_str();
            let length = words.iter().map(|word| word.len()).sum::<usize>() + words.len();
            (opens_path(path, words))
                .then(|| path.get(..length.saturating_sub(1)))
                .flatten()
        })
    }
}

/// Returns the first word of `path`.
pub(crate) fn first_word(path: &str) -> &str {
    path.split(' ').next().unwrap_or(path)
}

/// Returns whether `words` are the first words of `path`, and not all of it.
pub(crate) fn opens_path<S: AsRef<str>>(path: &str, words: &[S]) -> bool {
    let parts: Vec<&str> = path.split(' ').collect();
    parts.len() > words.len()
        && (parts.iter().zip(words)).all(|(word, given)| *word == given.as_ref())
}
