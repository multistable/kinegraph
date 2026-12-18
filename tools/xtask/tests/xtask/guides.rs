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
chain = { tokens = 85 }
kind = [
  { name = "root hub", file = "AGENTS.md", lines = 6, tokens = 100 },
  { name = "hub with a language", file = "**/AGENTS.md", language = true, lines = 3, tokens = 100 },
  { name = "hub", file = "**/AGENTS.md", lines = 2, tokens = 100 },
]
"#;

/// Each link leads somewhere, each guide keeps to its budget, and each name after "held by" holds.
///
/// Scenario: a root hub with links to a file, a heading, a file that is not there, a heading that is not there, an outside page and one in a code block; and with names after "held by" that are a check, a rule of ours, a tool's rule, a test, a path, a rule that has no file, a check and a path that are not there, and a name that nothing holds. Below it, a hub one line over its budget, and one at its larger budget for a `## Language` section; together with the root, the second is one token over the chain's budget and the first one under it.
///
/// Expected behavior:
/// - it exits 1, and names each fault with its file and line, and nothing else;
/// - without the table `[guides]` it exits 2, and says what to do.
#[test]
fn a_guide_leads_somewhere_keeps_its_budget_and_names_what_holds() {
    let tree = Tree::new("guides", MEMBERS);
    tree.write("AGENTS.md", "[a](a/AGENTS.md), [b](gone.md), [c](b/AGENTS.md#language), [d](a/AGENTS.md#gone), [e](https://example.com)\n```\n[f](gone.md)\n```\nHeld by the check `layout`, `ast-grep/real`, `ruff/T201`, `a_test_holds` and `src/x.rs`.\nHeld by `ast-grep/gone`, by the check `rustfmt`, `src/gone.rs`, and by `nothing_holds_this`. Not `free`.\n");
    tree.write("a/AGENTS.md", "# A\none\ntwo\n");
    tree.write("b/AGENTS.md", "# B\n## Language\nthree\n");
    tree.write("tools/xtask/rules/real.rust.yml", "");
    tree.write("src/x.rs", "fn a_test_holds() {}\n");
    tree.run("git init --quiet");

    let said = tree.xtask("guides");

    let faults = [
        "AGENTS.md:1: `gone.md` leads to no file",
        "AGENTS.md:1: `a/AGENTS.md#gone` leads to no heading of `a/AGENTS.md`",
        "a/AGENTS.md:1: the hub holds 3 lines, and may hold 2",
        "b/AGENTS.md:1: with the hubs above it, it holds 86 tokens, and may hold 85",
        "AGENTS.md:6: `ast-grep/gone` is held by nothing: no check, rule, path or file of code names it",
        "AGENTS.md:6: `rustfmt` is held by nothing: no check, rule, path or file of code names it",
        "AGENTS.md:6: `src/gone.rs` is held by nothing: no check, rule, path or file of code names it",
        "AGENTS.md:6: `nothing_holds_this` is held by nothing: no check, rule, path or file of code names it",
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
