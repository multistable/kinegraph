// SPDX-License-Identifier: Apache-2.0
//! What the program answers where no leaf runs: the listing, of the tree's first words or of the leaves under some, and the program's version (command line §5, §7).
//!
//! Each is a result whose `command` is the program's name and the words given, whose `args` is `{}`, and which exits `0`. The listing of the first words holds the groups of the tree, each with its first words, a first word's sentence its leaf's description where it is a leaf's whole path, and its own in the tree otherwise; the listing of the leaves under the first words of paths holds each leaf whose path opens with them. Its next actions read its first item, `kinegraph describe <path>` for a leaf and `kinegraph <word>` for a first word that is no leaf's path, and then `kinegraph describe`. The version's next action is `kinegraph describe`.

use output::{
    FirstWord, Group, LeafItem, Line, Listing, NextAction, PROGRAM, Ran, Unwritten, Version,
};
use serde_json::Map;

use crate::Tree;
use crate::actions::{describe_leaf, describe_program, list};
use crate::given::cut;
use crate::tree::{first_word, opens_path};

/// Returns the line of the listing of `words`: of the tree's first words where it holds none, and otherwise of the leaves whose paths open with them.
///
/// # Errors
///
/// [`Unwritten::NotJson`] where the listing cannot be written as JSON, which would be a fault of the program.
pub fn listing_line(tree: &Tree, words: &[String]) -> Result<Line, Unwritten> {
    let (listing, first) = if words.is_empty() {
        first_words(tree)
    } else {
        leaves_under(tree, words)
    };
    let ran = Ran::of(Map::new(), &listing)?;
    let command = command_of(words);
    let next_actions = first.into_iter().chain([describe_program()]).collect();
    Ok(Line::of_result(command, ran, next_actions))
}

/// Returns the `command` of words that name no leaf: the program's name, and the words one space apart, cut as a text that the caller gave is.
pub(crate) fn command_of<S: std::borrow::Borrow<str>>(words: &[S]) -> String {
    if words.is_empty() {
        PROGRAM.to_owned()
    } else {
        format!("{PROGRAM} {}", cut(&words.join(" ")))
    }
}

/// Returns the line of the program's version, `version`.
///
/// # Errors
///
/// [`Unwritten::NotJson`] where the version cannot be written as JSON, which would be a fault of the program.
pub fn version_line(version: &str) -> Result<Line, Unwritten> {
    let version = Version {
        version: version.to_owned(),
    };
    let ran = Ran::of(Map::new(), &version)?;
    Ok(Line::of_result(
        PROGRAM.to_owned(),
        ran,
        vec![describe_program()],
    ))
}

/// Returns the listing of the tree's first words, in its groups, and the next action that reads its first item.
fn first_words(tree: &Tree) -> (Listing, Option<NextAction>) {
    let mut first = None;
    let mut groups = Vec::new();
    for leaves in tree.groups() {
        let mut first_words: Vec<FirstWord> = Vec::new();
        for leaf in leaves {
            let word = first_word(&leaf.leaf().path);
            if first_words.iter().any(|said| said.word == word) {
                continue;
            }
            let (description, reads) = match tree.leaf(word) {
                Some(whole) => (whole.leaf().description.clone(), describe_leaf(word)),
                None => (
                    tree.sentence(word).unwrap_or_default().to_owned(),
                    list(word),
                ),
            };
            first.get_or_insert(reads);
            first_words.push(FirstWord {
                word: word.to_owned(),
                description,
            });
        }
        if !first_words.is_empty() {
            groups.push(Group { first_words });
        }
    }
    (Listing::Groups(groups), first)
}

/// Returns the listing of each leaf whose path opens with `words`, and the next action that describes the first.
fn leaves_under(tree: &Tree, words: &[String]) -> (Listing, Option<NextAction>) {
    let leaves: Vec<LeafItem> = (tree.leaves().iter())
        .filter(|leaf| opens_path(&leaf.leaf().path, words))
        .map(|leaf| LeafItem {
            path: leaf.leaf().path.clone(),
            description: leaf.leaf().description.clone(),
        })
        .collect();
    let first = leaves.first().map(|leaf| describe_leaf(&leaf.path));
    (Listing::Leaves(leaves), first)
}
