// SPDX-License-Identifier: Apache-2.0
//! The next actions that describe, each made from the tree and its names alone and never from a word as the caller wrote it (command line §2, §10), the next action that serves a project's folder with `dev`, of a folder that the system resolved, and the one rule by which a refusal's next actions are put together: each command once, where it first stands, so that the order in which each first stands is the order that the page gives. A result's next actions are not put through it.
//!
//! A next action runs as it is written (command line §2), so a word of it that the tree does not state, a word of a name that the pages give, is written as one shell word by [`shell_words`]: bare where it holds only the letters and digits of ASCII and `_ . @ : / % + , -`, and otherwise in single quotes, with each `'` in it written as `'\''`. `sh`, `bash` and `zsh` each read such a word back as it was.

use std::path::Path;

use output::{Asks, LeafDescription, NextAction, PROGRAM};

use crate::described::DESCRIBE;

/// Returns the next action that runs `leaf`'s first example, as it is written, where it has one: an example of a leaf that asks a server names the development server, so its description says that it asks that server (command line §6).
pub(crate) fn first_example(leaf: &LeafDescription) -> Option<NextAction> {
    let leaf = leaf.leaf();
    let path = &leaf.path;
    let description = match leaf.asks {
        Asks::Server { permissions: _ } => {
            format!("Run the first example of `{path}`, which asks the server in development.")
        }
        Asks::NoServer => format!("Run the first example of `{path}`."),
    };
    let example = leaf.examples.first()?;
    Some(NextAction {
        command: example.clone(),
        description,
    })
}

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

/// Returns `value`, a value that the program or a server found, as one shell word: bare where it holds only the letters and digits of ASCII and `_ . @ : / % + , -`, and otherwise in single quotes, with each `'` in it written as `'\''` (command line §2).
#[must_use]
pub fn shell_word(value: &str) -> String {
    let bare = |letter: char| letter.is_ascii_alphanumeric() || "_.@:/%+,-".contains(letter);
    if !value.is_empty() && value.chars().all(bare) {
        value.to_owned()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

/// Returns the words of `name`, one space apart, each written as one shell word: bare where it holds only the letters and digits of ASCII and `_ . @ : / % + , -`, and otherwise in single quotes, with each `'` in it written as `'\''`. A word with `=` is quoted, since `zsh` reads a word that opens with it as a command's path.
pub(crate) fn shell_words(name: &str) -> String {
    (name.split(' '))
        .map(shell_word)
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

/// Returns the next action that describes the leaf of `path`, a path of the tree.
#[must_use]
pub fn describe_leaf(path: &str) -> NextAction {
    NextAction {
        command: format!("{PROGRAM} {DESCRIBE} {path}"),
        description: format!("Describe `{path}`: its arguments, its options and its examples."),
    }
}

/// Returns the next action that serves the project in `folder`, a folder as the system resolves it, with `dev`, the folder written as one shell word; or none where `folder` is no UTF-8 text, since a next action runs as it is written, and one that cannot be written is left out (command line §2). `init` and `test` each give it (project §3, command line §8).
#[must_use]
pub fn dev_of(folder: &Path) -> Option<NextAction> {
    let folder = shell_word(folder.to_str()?);
    Some(NextAction {
        command: format!("{PROGRAM} dev {folder}"),
        description: "Serve the project's folder on this machine while its author works on it."
            .to_owned(),
    })
}

/// Returns the next action that lists the leaves under `words`, the first words of paths.
pub(crate) fn list(words: &str) -> NextAction {
    NextAction {
        command: format!("{PROGRAM} {words}"),
        description: format!("List the leaves under `{words}`."),
    }
}

#[cfg(test)]
mod tests {
    use super::shell_words;

    /// A word is written bare where every character of it is of the bare set, and otherwise in single quotes, with each `'` in it written as `'\''`.
    ///
    /// Scenario: `shell_words` is given a word of every character of the bare set, two words of it, and words that hold an apostrophe, `$`, `*`, `"`, `;`, `=`, a letter beyond ASCII, and nothing at all.
    ///
    /// Expected behavior:
    /// - the word of every bare character, and each of two such words, is unchanged;
    /// - `a'b` gives `'a'\''b'`, and `$x`, `a*`, `a"b`, `a;b`, `a=b`, `=a` and `é` are each in single quotes;
    /// - the empty word gives `''`.
    #[test]
    fn a_word_is_bare_only_where_each_character_is_of_the_bare_set() {
        let bare = "azAZ09_.@:/%+,-";
        assert_eq!(shell_words(bare), bare);
        assert_eq!(shell_words("store version"), "store version");
        assert_eq!(shell_words("a'b"), "'a'\\''b'");
        for (word, written) in [
            ("$x", "'$x'"),
            ("a*", "'a*'"),
            ("a\"b", "'a\"b'"),
            ("a;b", "'a;b'"),
            ("a=b", "'a=b'"),
            ("=a", "'=a'"),
            ("é", "'é'"),
        ] {
            assert_eq!(shell_words(word), written, "{word}");
        }
        assert_eq!(shell_words(""), "''");
    }
}
