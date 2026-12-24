// SPDX-License-Identifier: Apache-2.0
//! The next actions that describe, each made from the tree alone and never from a word as the caller wrote it (command line §2, §10), and the one rule by which a line's next actions are put together: each command once, where it first stands, so that the order in which each first stands is the order that the page gives.

use output::{Line, NextAction, Ran};

use crate::words::PROGRAM;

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

/// Returns the line of `command`, which says the result `ran`, followed by `actions`, each command once.
pub(crate) fn answered(
    command: String,
    ran: Ran,
    actions: impl IntoIterator<Item = NextAction>,
) -> Line {
    Line::of_result(command, ran, once(actions))
}

/// Returns the next action that describes the program, which lists every leaf.
pub(crate) fn describe_program() -> NextAction {
    NextAction {
        command: format!("{PROGRAM} describe"),
        description: "Describe the program: its version, and every leaf of its tree.".to_owned(),
    }
}

/// Returns the next action that describes the leaf of `path`.
pub(crate) fn describe_leaf(path: &str) -> NextAction {
    NextAction {
        command: format!("{PROGRAM} describe {path}"),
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
