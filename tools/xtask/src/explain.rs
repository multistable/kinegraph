// SPDX-License-Identifier: Apache-2.0
//! `explain`: why a rule holds and what to do, in its own words. A rule of ours is printed from its file; a tool's rule is pointed to the tool's own explanation.

use std::io::{self, Write};

use crate::UNJUDGED;

/// The folder of our own rules, one file for each rule and language.
const RULES: &str = "tools/xtask/rules";

/// Each tool's prefix of a rule's name in a finding, and where the tool explains `{rule}`.
const TOOLS: [(&str, &str); 7] = [
    (
        "ruff/",
        "`uv run --directory python ruff rule {rule}` explains it",
    ),
    (
        "clippy/",
        "https://rust-lang.github.io/rust-clippy/stable/index.html#{rule}",
    ),
    (
        "rustc/",
        "https://doc.rust-lang.org/rustc/lints/listing/index.html, under `{rule}`",
    ),
    (
        "rustdoc/",
        "https://doc.rust-lang.org/rustdoc/lints.html#{rule}",
    ),
    (
        "oxlint/",
        "https://oxc.rs/docs/guide/usage/linter/rules/{rule}.html",
    ),
    (
        "pyright/",
        "https://microsoft.github.io/pyright/#/configuration?id={rule}",
    ),
    (
        "tsc/",
        "TypeScript's error {rule}, whose message says what is wrong",
    ),
];

/// Prints what `rule`, as a finding names it, holds and how to mend it, and returns the exit: 0, or 2 for a rule that no file and no tool names.
pub(crate) fn run(rule: &str, out: &mut impl Write, err: &mut impl Write) -> io::Result<u8> {
    let own = rule.strip_prefix("ast-grep/").unwrap_or(rule);
    let mut files: Vec<_> = std::fs::read_dir(RULES)
        .into_iter()
        .flatten()
        .flatten()
        .map(|file| file.path())
        .collect();
    files.retain(|file| {
        file.file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_suffix(".yml"))
            .and_then(|name| name.rsplit_once('.'))
            .is_some_and(|(name, _)| name == own)
    });
    files.sort();
    for file in &files {
        let text = std::fs::read_to_string(file)?;
        // The opening comment, then the message and its help, as the file holds them.
        let said = text
            .lines()
            .filter(|line| !line.starts_with("# SPDX"))
            .take_while(|line| {
                !line.starts_with("rule:")
                    && !line.starts_with("files:")
                    && !line.starts_with("ignores:")
                    && !line.starts_with("utils:")
            });
        writeln!(out, "{}:", file.display())?;
        for line in said.filter(|line| {
            line.starts_with('#') || line.starts_with("  ") || line.starts_with("message")
        }) {
            writeln!(out, "  {}", line.trim_start_matches("# "))?;
        }
    }
    if !files.is_empty() {
        return Ok(0);
    }
    let told = TOOLS
        .iter()
        .find_map(|(prefix, page)| Some(page.replace("{rule}", rule.strip_prefix(prefix)?)));
    if let Some(told) = told {
        writeln!(out, "{told}")?;
        return Ok(0);
    }
    writeln!(err, "xtask: `{rule}` is no rule of `{RULES}` and of no tool that `explain` knows — fix: If a check of `members.toml` printed it, the finding's fix is its mend, and the check's `run` names the program that printed it; otherwise give the rule as a finding names it, such as `ruff/T201` or `closed-set`.").map(|()| UNJUDGED)
}
