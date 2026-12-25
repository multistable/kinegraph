// SPDX-License-Identifier: Apache-2.0
//! The next actions that describe, each made from the tree and its names alone and never from a word as the caller wrote it (command line §2, §10), and the one rule by which a refusal's next actions are put together: each command once, where it first stands, so that the order in which each first stands is the order that the page gives. A result's next actions are not put through it.
//!
//! A next action runs as it is written (command line §2), so a word of it that the tree does not state, a word of a name that the pages give, is written as one shell word by [`shell_words`]: bare where it holds only letters, digits and `_ . @ : / % + , = -`, and otherwise in single quotes, with each `'` in it written as `'\''`. `sh`, `bash` and `zsh` each read such a word back as it was.

use output::{NextAction, PROGRAM};

use crate::described::DESCRIBE;

/// Returns `actions`, a line's next actions in their order, with each command once, where it first stands.
pub(crate) fn once(actions: impl IntoIterator<Item = NextAction>) -> Vec<NextAction> {
    let mut kept: Vec<NextAction> = Vec::new();
    for action in actions {
        if !kept.iter().any(|earlier| earlier.command == action.command) {
            kept.push(action);
        }
    }
    kept
}

/// Returns the words of `name`, one space apart, each written as one shell word: bare where it holds only letters, digits and `_ . @ : / % + , = -`, and otherwise in single quotes, with each `'` in it written as `'\''`.
pub(crate) fn shell_words(name: &str) -> String {
    let bare = |letter: char| letter.is_ascii_alphanumeric() || "_.@:/%+,=-".contains(letter);
    (name.split(' '))
        .map(|word| {
            if !word.is_empty() && word.chars().all(bare) {
                word.to_owned()
            } else {
                format!("'{}'", word.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

/// Returns the next action that describes the program, which lists every leaf.
pub(crate) fn describe_program() -> NextAction {
    NextAction {
        command: format!("{PROGRAM} {DESCRIBE}"),
        description: "Describe the program: its version, and every leaf of its tree.".to_owned(),
    }
}

/// Returns the next action that describes the leaf of `path`.
pub(crate) fn describe_leaf(path: &str) -> NextAction {
    NextAction {
        command: format!("{PROGRAM} {DESCRIBE} {path}"),
        description: format!("Describe `{path}`: its arguments, its options and its examples."),
    }
}

/// Returns the next action that lists the leaves under `words`, the first words of paths.
pub(crate) fn list(words: &str) -> NextAction {
    NextAction {
        command: format!("{PROGRAM} {words}"),
        description: format!("List the leaves under `{words}`."),
    }
}
