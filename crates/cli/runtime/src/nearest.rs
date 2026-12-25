// SPDX-License-Identifier: Apache-2.0
//! What is nearest to words that name nothing, by edit distance over code points (command line §5).
//!
//! Written again from `src/nearest.rs` of the crate `munus-cli` of <https://github.com/multistable/munus> at 5788f814411d9ab7c18b1f502f3bcaed481468a1, as `ORIGIN.md` says.
//!
//! The path or first word nearest to an invocation's positional words is measured word for word: each word of a candidate against the given word in its place, and a word that has no given word in its place counts its length. Of the candidates at the least distance, the first in the order of the tree leads, a first word that is no leaf's path standing just before its first leaf. The name nearest to one that `describe` refuses is measured the same way, each word of the refused name beyond a candidate's counting its length too, and of names at the least distance the first by its kind leads, in the order of command line §7's table, and within a kind byte by byte. The options nearest to one that a leaf lacks are at most three, the nearest first, and of options at the same distance the first in the leaf's order.

use crate::tree::first_word;
use crate::{Names, Tree};

/// How many options a refusal names as the nearest to one that the leaf lacks.
const CLOSEST: usize = 3;

/// What may be nearest to an invocation's positional words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Candidate<'t> {
    /// A leaf's path.
    Path(&'t str),
    /// A first word that is no leaf's path.
    FirstWord(&'t str),
}

/// Returns the edit distance between `left` and `right`, over code points: an insertion, a removal and a replacement each count one.
pub(crate) fn distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut above: Vec<usize> = (0..=right.len()).collect();
    for (row, here) in left.chars().enumerate() {
        let mut current = vec![row + 1];
        for (column, there) in right.iter().enumerate() {
            let replace = above
                .get(column)
                .map_or(usize::MAX, |cell| cell + usize::from(here != *there));
            let remove = above.get(column + 1).map_or(usize::MAX, |cell| cell + 1);
            let insert = current.last().map_or(usize::MAX, |cell| cell + 1);
            current.push(replace.min(remove).min(insert));
        }
        above = current;
    }
    above.last().copied().unwrap_or(0)
}

/// Returns the distance of `candidate`'s words from `given`, word for word, a word with no given word in its place counting its length.
fn apart(candidate: &str, given: &[&str]) -> usize {
    (candidate.split(' ').enumerate())
        .map(|(place, word)| {
            given
                .get(place)
                .map_or_else(|| word.chars().count(), |given| distance(word, given))
        })
        .sum()
}

/// Returns the path or first word of `tree` nearest to `given`, the first positional words of an invocation, where the tree has a leaf: of those at the least distance, the first in the tree's order, a first word that is no leaf's path standing just before its first leaf.
pub(crate) fn nearest<'t>(tree: &'t Tree, given: &[&str]) -> Option<Candidate<'t>> {
    let mut candidates: Vec<Candidate<'t>> = Vec::new();
    for leaf in tree.leaves() {
        let path = leaf.leaf().path.as_str();
        let first = first_word(path);
        let named = Candidate::FirstWord(first);
        if first != path && tree.leaf(first).is_none() && !candidates.contains(&named) {
            candidates.push(named);
        }
        candidates.push(Candidate::Path(path));
    }
    let measured = candidates.into_iter().map(|candidate| match candidate {
        Candidate::Path(words) | Candidate::FirstWord(words) => (apart(words, given), candidate),
    });
    let mut least: Option<(usize, Candidate<'t>)> = None;
    for (far, candidate) in measured {
        if least.is_none_or(|(nearest, _)| far < nearest) {
            least = Some((far, candidate));
        }
    }
    least.map(|(_, candidate)| candidate)
}

/// Which kind of name is nearest to one that `describe` refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Nearest {
    /// A leaf's path.
    Leaf,
    /// A name of another kind.
    Name,
}

/// Returns the name of `names` nearest to `given`, the words of a name that `describe` refused, where there is one, and whether it is a leaf's path: each word of a name against the given word in its place, and a word on either side with none in its place counting its length; of the names at the least distance, the first by its kind, in the order of command line §7's table, and within a kind the first byte by byte.
pub(crate) fn nearest_name<'n>(names: &'n Names<'_>, given: &[&str]) -> Option<(&'n str, Nearest)> {
    (names.ranked().into_iter())
        .map(|(rank, name)| {
            let beyond: usize = (given.iter().skip(name.split(' ').count()))
                .map(|word| word.chars().count())
                .sum();
            (apart(name, given) + beyond, rank, name)
        })
        .min()
        .map(|(_, rank, name)| {
            let kind = if rank == 0 {
                Nearest::Leaf
            } else {
                Nearest::Name
            };
            (name, kind)
        })
}

/// Returns at most three of `options`, those nearest to `option`, the nearest first.
pub(crate) fn closest(option: &str, options: &[String]) -> Vec<String> {
    let mut measured: Vec<(usize, &String)> = (options.iter())
        .map(|candidate| (distance(option, candidate), candidate))
        .collect();
    measured.sort_by_key(|(far, _)| *far);
    (measured.into_iter())
        .take(CLOSEST)
        .map(|(_, candidate)| candidate.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::distance;

    /// The distance counts each insertion, removal and replacement of a code point as one, and a swap of two neighbours as two.
    ///
    /// Scenario: the distance is taken between two empty texts, a word and itself, words one change apart, two neighbours swapped, `kitten` and `sitting`, and two words of letters beyond ASCII.
    ///
    /// Expected behavior:
    /// - two empty texts, and `check` and itself, are 0 apart;
    /// - `chek` and `check`, `checks` and `check`, and `chuck` and `check` are 1 apart;
    /// - `hcek` and `chek` are 2 apart;
    /// - `kitten` and `sitting` are 3 apart;
    /// - `naïve` and `naive` are 1 apart, a code point being one, whatever its bytes.
    #[test]
    fn the_distance_counts_each_change_of_a_code_point_as_one() {
        assert_eq!(distance("", ""), 0);
        assert_eq!(distance("check", "check"), 0);
        assert_eq!(distance("chek", "check"), 1);
        assert_eq!(distance("checks", "check"), 1);
        assert_eq!(distance("chuck", "check"), 1);
        assert_eq!(distance("hcek", "chek"), 2);
        assert_eq!(distance("kitten", "sitting"), 3);
        assert_eq!(distance("naïve", "naive"), 1);
    }
}
