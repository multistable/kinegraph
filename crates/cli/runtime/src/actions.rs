// SPDX-License-Identifier: Apache-2.0
//! The next actions that describe, each made from the tree alone and never from a word as the caller wrote it (command line §2, §10).

use output::NextAction;

use crate::words::PROGRAM;

/// Returns the next action that describes the program, which lists every leaf.
pub(crate) fn describe() -> NextAction {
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
