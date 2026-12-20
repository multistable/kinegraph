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

/// This repository passes the check `words`: the list holds no ordinary word, and the repository says none of its phrases outside a table of what is not said; and each page of `docs/spec/` that keeps such a table is one that §3 of `docs/spec/contexts.md` lets keep one.
///
/// Scenario: a copy of this repository as it stands, and `words` run over it.
///
/// Expected behavior:
/// - it exits 0 and prints nothing.
#[test]
fn this_repository_passes_the_check_words() {
    let tree = Tree::copy("words-here");
    let said = tree.xtask("words");
    assert_eq!(
        (said.exit, said.out.as_str()),
        (Some(0), ""),
        "{}",
        said.err
    );
}

/// A table of what is not said, as a page of a test's tree keeps it.
const TABLE: &str = "| Not said | Said |\n|---|---|\n| warp | engine |\n";

/// Returns what `words` says of the page at `at`, the line of its table's header, which may keep no table.
fn refused(at: &str) -> String {
    format!(
        "[ERROR] {at}: It keeps a table headed `| Not said | Said |`, but it is not a context's own page, one of the program's pages that `docs/spec/contexts.md` names, or a page that a context's page names under \"Never says\"\n"
    )
}

/// Returns the first context's page: it keeps a table, its part that opens `opening` links `named`, and it links the fourth page before and after that part.
fn alpha(opening: &str, named: &str) -> String {
    format!(
        "# Alpha\n\n**Owns:** a word of [the fourth](fourth.md).\n\n{opening} what these pages list as never said: {named}.\n\n{TABLE}\n**Translates at:** [the fourth](fourth.md).\n"
    )
}

/// Returns the contexts' page: it links the fourth page on one line, and on a line that opens `opening` links the program's page and says `also`.
fn contexts(opening: &str, also: &str) -> String {
    format!(
        "| word | [the fourth](fourth.md) |\n\n{opening} are on the [program](program.md) page{also}.\n"
    )
}

/// Returns a repository of the test `name`, with a map of two contexts. The first context's page is `alpha`'s, naming the page `one` under "Never says". The second's links the fourth page on a line that holds "Never says" after its start, and after a heading that ends its part under "Never says". The contexts' page is `contexts`' for the program's own words. The pages `one`, `program` and `fourth` each keep a table, the fourth's header with a space after it, and a file outside the specification keeps one.
fn pages(name: &str) -> Tree {
    let tree = Tree::new(name, "");
    tree.write(
        "tools/xtask/words.toml",
        "[[phrase]]\nsaid = \"warp drive\"\ninstead = \"engine\"\n",
    );
    tree.write(
        "crates/map.toml",
        "rows = []\ncontexts = [\"alpha\", \"beta\"]\nlayers = []\nui = []\nstrangers = []\n[imports-alone]\n[imported-only-by]\n",
    );
    tree.write("docs/spec/alpha.md", &alpha("Never says", "[one](one.md)"));
    tree.write(
        "docs/spec/beta.md",
        "# Beta\n\nIts part \"Never says\" is below [the fourth](fourth.md).\n\nNever says what no page lists.\n\n## Laws\n\nThe [fourth](fourth.md) page.\n",
    );
    tree.write("docs/spec/one.md", TABLE);
    tree.write(
        "docs/spec/contexts.md",
        &contexts("The program's own words", ""),
    );
    tree.write("docs/spec/program.md", TABLE);
    let spaced = TABLE.replace("Said |\n|---", "Said | \n|---");
    tree.write("docs/spec/fourth.md", &format!("# Fourth\n\n{spaced}"));
    tree.write("notes.md", TABLE);
    tree.run("git init --quiet");
    tree
}

/// A page of the specification that keeps a table of what is not said is refused, unless it is a context's own page, one of the program's pages that the contexts' page names on its line on the program's own words, or a page that a context's page names under "Never says".
///
/// Scenario: the repository of `pages`; then the first context's page names the fourth under "Never says"; then the map is taken away.
///
/// Expected behavior:
/// - it exits 1, and names the fourth page at its table's line, and nothing else: a link outside those lines names no page, a line that opens otherwise starts no part, a heading ends one, a header with a space after it is a header, and a file outside the specification is passed over;
/// - once the context's page names it under "Never says", it exits 0 and prints nothing;
/// - without the map it exits 2, and says what to do.
#[test]
fn an_unnamed_page_of_what_is_not_said_is_refused() {
    let tree = pages("words-pages");

    let said = tree.xtask("words");
    let fourth = refused("docs/spec/fourth.md:3");
    assert_eq!(
        (said.exit, said.out.as_str()),
        (Some(1), fourth.as_str()),
        "{}",
        said.err
    );

    let both = "[one](one.md) and [the fourth](fourth.md)";
    tree.write("docs/spec/alpha.md", &alpha("Never says", both));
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

/// A line names only pages other than its own, and only as it is written: a context's "Never says" and the contexts' line on the program's own words name none where they open in lower case, and a link to the page that holds it names no page, whether it gives a path or not.
///
/// Scenario: the repository of `pages`; then the first context's page names the fourth too, in a part that opens "never says", in lower case; then, with that part opening "Never says", the contexts' line opens "the program's own words", in lower case; then the contexts' page keeps a table, and on its line on the program's own words links a heading of its own twice, once with no path and once by its own name.
///
/// Expected behavior:
/// - with the part in lower case, it exits 1, and names both pages that the part links;
/// - with the line in lower case, it exits 1, and names the program's page;
/// - with the contexts' page keeping a table, it exits 1, and names that page.
#[test]
fn a_line_names_only_other_pages_and_only_as_written() {
    let tree = pages("words-lines");
    let both = "[one](one.md) and [the fourth](fourth.md)";

    tree.write("docs/spec/alpha.md", &alpha("never says", both));
    let said = tree.xtask("words");
    let linked = refused("docs/spec/fourth.md:3") + &refused("docs/spec/one.md:1");
    assert_eq!(
        (said.exit, said.out.as_str()),
        (Some(1), linked.as_str()),
        "{}",
        said.err
    );

    tree.write("docs/spec/alpha.md", &alpha("Never says", both));
    tree.write(
        "docs/spec/contexts.md",
        &contexts("the program's own words", ""),
    );
    let said = tree.xtask("words");
    let program = refused("docs/spec/program.md:1");
    assert_eq!(
        (said.exit, said.out.as_str()),
        (Some(1), program.as_str()),
        "{}",
        said.err
    );

    let own = contexts(
        "The program's own words",
        ", and [below](#not-said) and [above](contexts.md#not-said)",
    );
    tree.write("docs/spec/contexts.md", &format!("{own}\n{TABLE}"));
    let said = tree.xtask("words");
    let page = refused("docs/spec/contexts.md:5");
    assert_eq!(
        (said.exit, said.out.as_str()),
        (Some(1), page.as_str()),
        "{}",
        said.err
    );
}
