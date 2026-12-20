// SPDX-License-Identifier: Apache-2.0
//! The phrases never said, and the pages that keep a table of them, held over a repository of a test's own and over this one.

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

/// A page of the specification that keeps a table of what is not said is refused, unless it is a context's own page, one of the program's pages that the contexts' page names, or a page that a context's never-says names.
///
/// Scenario: a map of two contexts, one of whose pages keeps a table and names a page of one in its never-says, and links a fourth before and after it; a contexts' page that names a page of one on its line on the program's own words, and links the fourth in another line; the fourth, which keeps one too; and a file outside the specification that keeps one. Then the context's never-says names the fourth, and then the map is taken away.
///
/// Expected behavior:
/// - it exits 1, and names the fourth page at its table's line, and nothing else: a link outside those lines names no page, and a file outside the specification is passed over;
/// - once the never-says names it, it exits 0 and prints nothing;
/// - without the map it exits 2, and says what to do.
#[test]
fn an_unnamed_page_of_what_is_not_said_is_refused() {
    let tree = Tree::new("words-pages", "");
    let table = "| Not said | Said |\n|---|---|\n| warp | engine |\n";
    tree.write(
        "tools/xtask/words.toml",
        "[[phrase]]\nsaid = \"warp drive\"\ninstead = \"engine\"\n",
    );
    tree.write("crates/map.toml", "contexts = [\"alpha\", \"beta\"]\n");
    let alpha = |named: &str| {
        format!(
            "# Alpha\n\n**Owns:** a word of [the fourth](fourth.md).\n\nNever says what these pages list as never said: {named}.\n\n{table}\n**Translates at:** [the fourth](fourth.md).\n"
        )
    };
    tree.write("docs/spec/alpha.md", &alpha("[one](one.md)"));
    tree.write("docs/spec/beta.md", "# Beta\n");
    tree.write("docs/spec/one.md", table);
    tree.write(
        "docs/spec/contexts.md",
        "| word | [the fourth](fourth.md) |\n\nThe program's own words are on the [program](program.md) page.\n",
    );
    tree.write("docs/spec/program.md", table);
    tree.write("docs/spec/fourth.md", &format!("# Fourth\n\n{table}"));
    tree.write("notes.md", table);
    tree.run("git init --quiet");

    let said = tree.xtask("words");
    assert_eq!(
        (said.exit, said.out.as_str()),
        (
            Some(1),
            "[ERROR] docs/spec/fourth.md:3: It keeps a table headed `| Not said | Said |`, but it is not a context's own page, one of the program's pages that `docs/spec/contexts.md` names, or a page that a context's never-says names\n"
        ),
        "{}",
        said.err
    );

    tree.write(
        "docs/spec/alpha.md",
        &alpha("[one](one.md) and [the fourth](fourth.md)"),
    );
    let said = tree.xtask("words");
    assert_eq!(
        (said.exit, said.out.as_str()),
        (Some(0), ""),
        "{}",
        said.err
    );

    tree.run("rm crates/map.toml");
    let said = tree.xtask("words");
    assert_eq!(said.exit, Some(2));
    assert!(said.err.contains("fix: "), "{}", said.err);
}
