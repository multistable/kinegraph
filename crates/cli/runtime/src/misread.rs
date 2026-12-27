// SPDX-License-Identifier: Apache-2.0
//! Why an invocation's words are refused: each refusal of the reader's, with the line's `command` and next actions beside it (command line §5).
//!
//! Written again from `src/line/refused.rs` of the crate `munus-cli` of <https://github.com/multistable/munus> at 5788f814411d9ab7c18b1f502f3bcaed481468a1, as `ORIGIN.md` says.
//!
//! A refusal's next actions are made from the tree alone: a leaf's path and first example, a first word, and the program's description, never a word as the caller wrote it (command line §10). A text that the caller gave is carried in the details no longer than its first 128 characters.
//!
//! `describe`'s refusal of a name that is a name of none of the six kinds of command line §7 holds the name in its `args`, since the leaf read its arguments. It opens with the listing of the name's words where they spell the first words of paths, and otherwise with the name nearest to it, of the six kinds, each word on either side with none in its place counting its length, of names as near the first by its kind, in the order of §7's table, and within a kind byte by byte; then come `kinegraph describe describe`, of the leaf that refused, and `kinegraph describe` (command line §5).
//!
//! A refusal's list holds each command once, where it first stands, since `refused` puts it together through `once`.

use number::counted;
use output::{
    InvalidArgument, InvalidWord, LeafDescription, Line, NextAction, PROGRAM, ProgramRefusal,
    Refused, Said, UnknownLeaf, UnknownOption, Unmade,
};
use serde_json::{Map, Value};

use crate::actions::{describe_leaf, describe_program, first_example, list, once, shell_words};
use crate::described::{DESCRIBE, named};
use crate::given::{carried, cut};
use crate::listing::command_of;
use crate::nearest::{Candidate, Nearest, closest, nearest, nearest_name};
use crate::parameters::options;
use crate::ran::{Place, refused_line};
use crate::words::{HELP, HUMAN, VERBOSE, split};
use crate::{Asked, Invocation, Names, Tree};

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
    let index = counted(at + 1);
    let refusal = ProgramRefusal::InvalidWord(InvalidWord { index });
    refused(PROGRAM.to_owned(), refusal, Vec::new())
}

/// Returns the refusal of `command` for `refusal`, its next actions `first` and then the one that describes the program, each command once.
fn refused(command: String, refusal: ProgramRefusal, first: Vec<NextAction>) -> Misread {
    let next_actions = once(first.into_iter().chain([describe_program()])).into();
    Misread {
        command,
        refusal,
        args: None,
        next_actions,
    }
}

/// Returns the next action that describes `name`, the leaf or the name of another kind nearest to what was asked, as `kind` says: its command writes each word of the name as one shell word, and its description says the name as it is.
fn describe_nearest(name: &str, kind: Nearest) -> NextAction {
    let what = match kind {
        Nearest::Leaf => "leaf",
        Nearest::Name => "name",
    };
    NextAction {
        command: format!("{PROGRAM} {DESCRIBE} {}", shell_words(name)),
        description: format!("Describe `{name}`, the {what} nearest to what was asked."),
    }
}

/// Returns `describe`'s `unknown_leaf` of `name`, which is a name of none of the six kinds of `names`, its `args` holding the name.
pub(crate) fn unknown_name(names: &Names<'_>, name: &str) -> Misread {
    let given: Vec<&str> = name.split(' ').collect();
    let first = if let Some(words) = names.tree().opening(&given) {
        Some(list(words))
    } else {
        nearest_name(names, &given).map(|(nearest, kind)| describe_nearest(nearest, kind))
    };
    let refusal = ProgramRefusal::UnknownLeaf(UnknownLeaf { words: cut(name) });
    let first = first.into_iter().chain([describe_leaf(DESCRIBE)]).collect();
    Misread {
        args: Some(Box::new(carried(&named(Value::String(name.to_owned()))))),
        ..refused(format!("{PROGRAM} {DESCRIBE}"), refusal, first)
    }
}

/// Returns `unknown_leaf` of `given`, the positional words, which open with the path or first word nearest to them.
pub(crate) fn unknown_leaf(tree: &Tree, command: String, given: &[&str]) -> Misread {
    let words = cut(&given.join(" "));
    let nearest = nearest(tree, given).map(|candidate| match candidate {
        Candidate::Path(path) => describe_nearest(path, Nearest::Leaf),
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
    (first_example(leaf).into_iter())
        .chain([describe_leaf(path)])
        .collect()
}

/// Returns the line of `refusal`, a refusal of a variable that the program reads, which is judged before `--help` is answered (command line §5), of `invocation`, read against `tree`: where its words name a leaf, or ask for the help of a leaf's path, the line of that leaf's refusal, with the arguments that it read, as [`refused_line`] makes it; otherwise the line of a refusal whose `command` is the program's name and the words read as a path, whose next action describes the program.
///
/// # Errors
///
/// [`Unmade`] where the line is not made.
pub fn variable_line(
    tree: &Tree,
    invocation: &Invocation<'_>,
    refusal: &ProgramRefusal,
) -> Result<Line, Unmade> {
    let said = Refused::from(refusal);
    let command = match invocation.asked() {
        Asked::Run { leaf, args } => {
            return refused_line(leaf, args.as_ref().ok(), &Place::default(), said);
        }
        Asked::Help(path) => match tree.leaf(&path.join(" ")) {
            Some(leaf) => return refused_line(leaf, None, &Place::default(), said),
            None => command_of(path),
        },
        Asked::Listing(words) => command_of(words),
        Asked::Version => PROGRAM.to_owned(),
        Asked::Refused(misread) => misread.command.clone(),
    };
    refused(command, refusal.clone(), Vec::new()).line()
}
