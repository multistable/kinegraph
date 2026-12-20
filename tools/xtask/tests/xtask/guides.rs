// SPDX-License-Identifier: Apache-2.0
//! The guides, held over a small repository of a test's own.

use crate::tree::Tree;

/// One check, and budgets small enough to meet.
const MEMBERS: &str = r#"
[member.one]
holds = ""
[member.one.check.layout]
run = "true"
report = "cases"
fix = "x"
[guides]
chain = { tokens = 86 }
kind = [
  { name = "root hub", file = "AGENTS.md", lines = 6, tokens = 100 },
  { name = "hub with a language", file = "**/AGENTS.md", language = true, lines = 3, tokens = 100 },
  { name = "hub", file = "**/AGENTS.md", lines = 2, tokens = 100 },
]
"#;

/// Each link leads somewhere, each guide keeps to its budget, and each name after "held by" holds.
///
/// Scenario: a root hub with links to a file, a heading, a file that is not there, a heading that is not there, an outside page and one in a code block; and with names after "held by" that are a check, a rule of ours, a tool's rule, a test, a path, a rule that has no file, a check and a path that are not there, and a name that nothing holds. Below it, a hub one line over its budget, and one at its larger budget for a `## Language` section; together with the root, the second is one token over the chain's budget, by its last character, and the first one under it.
///
/// Expected behavior:
/// - it exits 1, and names each fault with its file and line, and nothing else;
/// - without the table `[guides]` it exits 2, and says what to do.
#[test]
fn a_guide_leads_somewhere_keeps_its_budget_and_names_what_holds() {
    let tree = Tree::new("guides", MEMBERS);
    tree.write("AGENTS.md", "[a](a/AGENTS.md), [b](gone.md), [c](b/AGENTS.md#language), [d](a/AGENTS.md#gone), [e](https://example.com)\n```\n[f](gone.md)\n```\nHeld by `a_test_holds`, the check `layout`, `ast-grep/real`, `ruff/T201` and `src/x.rs`.\nHeld by `ast-grep/gone`, by the check `rustfmt`, `src/gone.rs`, and by `nothing_holds_this`. Not `free`.\n");
    tree.write("a/AGENTS.md", "# A\none\ntwo\n");
    tree.write("b/AGENTS.md", "# B\n## Language\nthreee\n");
    tree.write("tools/xtask/rules/real.rust.yml", "");
    tree.write("src/x.rs", "fn a_test_holds() {}\n");
    tree.run("git init --quiet");

    let said = tree.xtask("guides");

    let faults = [
        "AGENTS.md:1: `gone.md` leads to no file",
        "AGENTS.md:1: `a/AGENTS.md#gone` leads to no heading of `a/AGENTS.md`",
        "a/AGENTS.md:1: the hub holds 3 lines, and may hold 2",
        "b/AGENTS.md:1: with the hubs above it, it holds 87 tokens, and may hold 86",
        "AGENTS.md:6: `ast-grep/gone` is held by nothing: no check, setting, rule, path or definition is named so",
        "AGENTS.md:6: `rustfmt` is held by nothing: no check, setting, rule, path or definition is named so",
        "AGENTS.md:6: `src/gone.rs` is held by nothing: no check, setting, rule, path or definition is named so",
        "AGENTS.md:6: `nothing_holds_this` is held by nothing: no check, setting, rule, path or definition is named so",
    ];
    let owed = faults
        .map(|fault| {
            format!(
                "[ERROR] {fault}
"
            )
        })
        .concat();
    assert_eq!((said.exit, said.out), (Some(1), owed), "{}", said.err);
    tree.write("members.toml", "");
    let said = tree.xtask("guides");
    assert_eq!((said.exit, said.out.as_str()), (Some(2), ""));
    assert!(
        said.err
            .contains("`members.toml` has no table `[guides]` of its form: "),
        "{}",
        said.err
    );
}

/// A name after "held by" holds only as what the words before it say, and else as a definition of that name.
///
/// Scenario: a hub says a check, a setting with the table it lies in, and a test that is defined; and names a check that is only a setting, a setting that is only a part of two longer keys, and a test that the code only calls and names in a comment, the second sentence over two lines. Then, after `in`, a test that is defined and two files that are not there; a list of checks whose last name is a test and no check; a setting that is only a value; and a quoted key of a JSON file and a plain one of a YAML file, in a table that is not there.
///
/// Expected behavior:
/// - it exits 1, and names the eight that hold nothing, each on its own line.
#[test]
fn a_name_holds_only_as_what_it_is_said_to_be() {
    let tree = Tree::new("held", MEMBERS);
    tree.write("AGENTS.md", "Held by the check `layout`, the setting `strict` in `[tool.x]`, and `a_test`.\nHeld by the check `strict`, the setting `timeout`,\nand by `called`.\nHeld by `a_test`, which runs in `not_called`, in `src/gone.rs` and in `gone.toml`.\nHeld by the check `layout`, `layout` and `a_test`.\nHeld by `a_test` in `x.toml` and the setting `xtask`. Held by the settings `quoted` and `plain` in `[gone.x]`.\n");
    tree.write(
        "x.toml",
        "[tool.x]\nstrict = true\ntimeouts = 1\nlong-timeout = 1\nrun = \"xtask\"\n",
    );
    tree.write("x.json", "{ \"quoted\": 1 }\n");
    tree.write("x.yaml", "plain: 1\n");
    tree.write(
        "src/x.rs",
        "fn a_test() { called(); } // called\nfn not_called() {}\n",
    );
    tree.run("git init --quiet");

    let said = tree.xtask("guides");

    let faults = [
        "AGENTS.md:2: `strict`",
        "AGENTS.md:2: `timeout`",
        "AGENTS.md:3: `called`",
        "AGENTS.md:4: `src/gone.rs`",
        "AGENTS.md:4: `gone.toml`",
        "AGENTS.md:5: `a_test`",
        "AGENTS.md:6: `xtask`",
        "AGENTS.md:6: `[gone.x]`",
    ];
    let owed = faults.map(|fault| format!("[ERROR] {fault} is held by nothing: no check, setting, rule, path or definition is named so\n")).concat();
    assert_eq!((said.exit, said.out), (Some(1), owed), "{}", said.err);
}

/// A link is read as GitHub reads it, and a text at its budget meets it.
///
/// Scenario: a root hub of 85 characters, which is 22 tokens rounded up and its budget, with links to a heading with `_`, to the second of two headings alike, to a third that is only in a fenced block, to a file written with `%20`, and one in inline code and one in a `~~~` block that lead nowhere; and a file that it links, which links itself with a title.
///
/// Expected behavior:
/// - it exits 1, and names only the heading in the fenced block.
#[test]
fn a_link_is_read_as_github_reads_it() {
    let members = MEMBERS.replace("lines = 6, tokens = 100", "lines = 6, tokens = 22");
    let tree = Tree::new("links", &members);
    tree.write(
        "AGENTS.md",
        "[a](b.md#a_b) [b](b.md#c-1) [c](b.md#d) [e](a%20b.md) `[f](g.md)`\n~~~\n[hh](i.md)\n~~~\n",
    );
    tree.write(
        "b.md",
        "# A_b\n# C\n# C\n```\n# D\n```\n[g](b.md \"its own page\")\n",
    );
    tree.write("a b.md", "");
    tree.run("git init --quiet");

    let said = tree.xtask("guides");

    assert_eq!(
        (said.exit, said.out.as_str()),
        (
            Some(1),
            "[ERROR] AGENTS.md:1: `b.md#d` leads to no heading of `b.md`\n"
        ),
        "{}",
        said.err
    );
}
