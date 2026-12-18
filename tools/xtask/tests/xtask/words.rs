// SPDX-License-Identifier: Apache-2.0
//! The phrases never said, held over a repository of a test's own and over this one.

use crate::tree::Tree;

/// A phrase of the list is refused at its line whatever its case, and a word that two senses share is not.
///
/// Scenario: a list of two made-up phrases, one written with a capital, so that this file says none of the real list's; a file that says one in other letters' case, a page that names both in a table headed `| Not said | Said |` and says one on the line after it, and a text that says "token" as what moves through a graph and as a bearer token.
///
/// Expected behavior:
/// - it exits 1, and names each line that says a phrase outside the table, with what is said instead, and nothing else;
/// - without the list it exits 2, and says what to do.
#[test]
fn a_phrase_never_said_is_refused_and_a_shared_word_is_not() {
    let tree = Tree::new("words", "");
    let list = "[[phrase]]\nsaid = \"warp drive\"\ninstead = \"engine\"\n[[phrase]]\nsaid = \"Flux capacitor\"\ninstead = \"store\"\n";
    tree.write("tools/xtask/words.toml", list);
    tree.write("a.md", "One line.\nIt holds a flux capacitor.\n");
    tree.write(
        "b.md",
        "| Not said | Said |\n|---|---|\n| warp drive, flux capacitor | engine, store |\nAfter it, a warp drive.\n",
    );
    tree.write(
        "c.rs",
        "// A token moves along an edge; a caller sends a bearer token.\n",
    );
    tree.run("git init --quiet");

    let said = tree.xtask("words");
    assert_eq!(
        (said.exit, said.out.as_str()),
        (
            Some(1),
            "[ERROR] a.md:2: It says \"Flux capacitor\", which is never said: say \"store\"\n[ERROR] b.md:4: It says \"warp drive\", which is never said: say \"engine\"\n"
        ),
        "{}",
        said.err
    );

    tree.run("rm tools/xtask/words.toml");
    let said = tree.xtask("words");
    assert_eq!(said.exit, Some(2));
    assert!(said.err.contains("fix: "), "{}", said.err);
}

/// The list holds no ordinary word: this repository says none of its phrases outside a table of what is not said.
///
/// Scenario: a copy of this repository as it stands, and `words` run over it.
///
/// Expected behavior:
/// - it exits 0 and prints nothing.
#[test]
fn this_repository_says_no_phrase_of_its_list() {
    let tree = Tree::copy("words-here");
    let said = tree.xtask("words");
    assert_eq!(
        (said.exit, said.out.as_str()),
        (Some(0), ""),
        "{}",
        said.err
    );
}
