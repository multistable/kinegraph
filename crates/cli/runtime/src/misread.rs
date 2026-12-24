// SPDX-License-Identifier: Apache-2.0
//! Why an invocation's words are refused: each refusal of the reader's, with the line's `command` and next actions beside it (command line §5).
//!
//! Written again from `src/line/refused.rs` of the crate `munus-cli` of <https://github.com/multistable/munus> at 5788f814411d9ab7c18b1f502f3bcaed481468a1, as `ORIGIN.md` says.
//!
//! A refusal's next actions are made from the tree alone: a leaf's path and first example, a first word, and the program's description, never a word as the caller wrote it (command line §10). A text that the caller gave is carried in the details no longer than its first 128 characters.
//!
//! `describe`'s refusal of a name that is no leaf's path holds the name in its `args`, since the leaf read its arguments. It opens with the listing of the name's words where they spell the first words of paths, and otherwise with the path nearest to the name, each word on either side with none in its place counting its length, of paths as near the first byte by byte; then come `kinegraph describe describe`, of the leaf that refused, but where it led already, and `kinegraph describe` (command line §5).

use std::num::NonZeroU32;

use output::{
    InvalidArgument, InvalidWord, LeafDescription, Line, NextAction, ProgramRefusal, Refused, Said,
    UnknownLeaf, UnknownOption, Unmade,
};
use serde_json::{Map, Value};

use crate::Tree;
use crate::actions::{describe, describe_leaf, list};
use crate::cut::{carried, cut};
use crate::described::{DESCRIBE, named};
use crate::nearest::{Candidate, closest, nearest, nearest_path};
use crate::parameters::options;
use crate::words::{HELP, HUMAN, PROGRAM, VERBOSE, split};

/// Why the words are refused, with what the line of the refusal says beside it.
#[derive(Clone, Debug, PartialEq)]
pub struct Misread {
    /// The program's name and the leaf's path, or the words that were read as a path.
    command: String,
    /// The refusal.
    refusal: ProgramRefusal,
    /// What the leaf ran with, where it read its arguments, boxed so that a refusal stays small.
    args: Option<Box<Map<String, Value>>>,
    /// What may follow, made from the tree alone, boxed as `args` is.
    next_actions: Box<[NextAction]>,
}

impl Misread {
    /// Returns the line's `command`: the program's name and the leaf's path, or the words that were read as a path.
    #[must_use]
    pub fn command(&self) -> &str {
        &self.command
    }

    /// Returns the refusal.
    #[must_use]
    pub const fn refusal(&self) -> &ProgramRefusal {
        &self.refusal
    }

    /// Returns the next actions, the most useful first.
    #[must_use]
    pub fn next_actions(&self) -> &[NextAction] {
        &self.next_actions
    }

    /// Returns the line of the refusal.
    ///
    /// # Errors
    ///
    /// [`Unmade`] where the line is not made, which a refusal of the reader's never is: its next actions end with one that describes.
    pub fn line(&self) -> Result<Line, Unmade> {
        let said = Said::Refusal(Refused {
            args: self.args.as_deref().cloned(),
            ..Refused::from(&self.refusal)
        });
        Line::new(self.command.clone(), said, self.next_actions.to_vec())
    }
}

/// Returns `invalid_word` of the word at `at` among the words after the program's name.
pub(crate) fn invalid_word(at: usize) -> Misread {
    let index = u32::try_from(at + 1).ok().and_then(NonZeroU32::new);
    let index = index.unwrap_or(NonZeroU32::MAX);
    let refusal = ProgramRefusal::InvalidWord(InvalidWord { index });
    refused(PROGRAM.to_owned(), refusal, Vec::new())
}

/// Returns the refusal of `command` for `refusal`, its next actions `first` and then the one that describes the program.
fn refused(command: String, refusal: ProgramRefusal, first: Vec<NextAction>) -> Misread {
    let next_actions = first.into_iter().chain([describe()]).collect();
    Misread {
        command,
        refusal,
        args: None,
        next_actions,
    }
}

/// Returns `describe`'s `unknown_leaf` of `name`, which is no leaf's path, its `args` holding the name.
pub(crate) fn unknown_name(tree: &Tree, name: &str) -> Misread {
    let given: Vec<&str> = name.split(' ').collect();
    let first = if let Some(words) = tree.opening(&given) {
        Some(list(words))
    } else {
        nearest_path(tree, &given).map(|path| NextAction {
            command: format!("{PROGRAM} {DESCRIBE} {path}"),
            description: format!("Describe `{path}`, the leaf nearest to what was asked."),
        })
    };
    let refusal = ProgramRefusal::UnknownLeaf(UnknownLeaf { words: cut(name) });
    let refusing = describe_leaf(DESCRIBE);
    let led = first
        .iter()
        .any(|action| action.command == refusing.command);
    let first = first
        .into_iter()
        .chain((!led).then_some(refusing))
        .collect();
    Misread {
        args: Some(Box::new(carried(&named(Value::String(name.to_owned()))))),
        ..refused(format!("{PROGRAM} {DESCRIBE}"), refusal, first)
    }
}

/// Returns `unknown_leaf` of `given`, the positional words, which open with the path or first word nearest to them.
pub(crate) fn unknown_leaf(tree: &Tree, command: String, given: &[&str]) -> Misread {
    let words = cut(&given.join(" "));
    let nearest = nearest(tree, given).map(|candidate| match candidate {
        Candidate::Path(path) => NextAction {
            command: format!("{PROGRAM} describe {path}"),
            description: format!("Describe `{path}`, the leaf nearest to what was asked."),
        },
        Candidate::FirstWord(word) => NextAction {
            command: format!("{PROGRAM} {word}"),
            description: format!(
                "List the leaves under `{word}`, the first word nearest to what was asked."
            ),
        },
    });
    let refusal = ProgramRefusal::UnknownLeaf(UnknownLeaf { words });
    refused(command, refusal, nearest.into_iter().collect())
}

/// Returns `unknown_option` of `word`, with `leaf`'s options nearest to it where a leaf is named.
pub(crate) fn unknown_option(
    leaf: Option<&LeafDescription>,
    command: String,
    word: &str,
) -> Misread {
    let (option, _) = split(word);
    let closest = leaf.map(|leaf| {
        let mut words: Vec<String> = options(leaf).into_iter().map(|(word, _)| word).collect();
        words.extend([HUMAN, HELP, VERBOSE].map(str::to_owned));
        closest(option, &words)
    });
    let option = cut(option);
    let refusal = ProgramRefusal::UnknownOption(UnknownOption { option, closest });
    let first = leaf.map_or_default(of_the_leaf);
    refused(command, refusal, first)
}

/// Returns `invalid_argument` of `argument`, which is to be `expected`, its next actions led by `leaf`'s where a leaf is named.
pub(crate) fn invalid_argument(
    leaf: Option<&LeafDescription>,
    command: String,
    argument: &str,
    expected: &str,
) -> Misread {
    let refusal = ProgramRefusal::InvalidArgument(InvalidArgument {
        argument: argument.to_owned(),
        expected: expected.to_owned(),
        valid: None,
    });
    refused(command, refusal, leaf.map_or_default(of_the_leaf))
}

/// Returns the next actions that open the refusal of a leaf's words: its first example, then its description.
fn of_the_leaf(leaf: &LeafDescription) -> Vec<NextAction> {
    let path = &leaf.leaf().path;
    let example = leaf.leaf().examples.first().map(|example| NextAction {
        command: example.clone(),
        description: format!("Run the first example of `{path}`."),
    });
    example.into_iter().chain([describe_leaf(path)]).collect()
}
