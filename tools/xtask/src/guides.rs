// SPDX-License-Identifier: Apache-2.0
//! The guides: each link of a Markdown file leads somewhere, each guide keeps to its budget, and each name that a guide gives after "held by" is something that holds. The budgets are the table `[guides]` of `members.toml`. A fault is a line `[ERROR] <path>:<line>: <what>`, the form that `members.toml` calls `cases`.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use crate::UNJUDGED;

/// The prefixes of a tool's own rules, which are read by their prefix alone.
const TOOLS: [&str; 7] = [
    "ruff/", "clippy/", "rustc/", "rustdoc/", "oxlint/", "pyright/", "tsc/",
];

/// The table of `members.toml` that this reads.
#[derive(Deserialize)]
struct Members {
    /// The budgets.
    guides: Budgets,
    /// The members, of which the names of the checks are read.
    member: toml::Table,
}

/// The most that guides may hold.
#[derive(Deserialize)]
struct Budgets {
    /// What the root hub and the hubs above a hub hold together with it.
    chain: Budget,
    /// The kinds of guide; a file is of the first whose pattern it meets.
    kind: Vec<Kind>,
}

/// A kind of guide, and its budget.
#[derive(Deserialize)]
struct Kind {
    /// Its name, as a fault says it.
    name: String,
    /// The pattern of its files' paths: `*` stands for a part of a path, or for the start of one, and `**` for any parts.
    file: String,
    /// Whether it is a kind only where the file holds a `## Language` section.
    #[serde(default)]
    language: bool,
    /// Its budget.
    #[serde(flatten)]
    budget: Budget,
}

/// The most lines, tokens of four characters, and bytes.
#[derive(Deserialize)]
struct Budget {
    /// Lines.
    lines: Option<usize>,
    /// Tokens, counted as four characters each.
    tokens: usize,
    /// Bytes.
    bytes: Option<usize>,
}

/// Prints each fault of the guides, and returns the exit: 1 for any, and 2 where `members.toml` or git cannot be read, which `err` says.
pub(crate) fn check(out: &mut impl Write, err: &mut impl Write) -> io::Result<u8> {
    let read = std::fs::read_to_string("members.toml").map_err(|error| error.to_string());
    let members =
        read.and_then(|text| toml::from_str::<Members>(&text).map_err(|error| error.to_string()));
    let listed = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output();
    let listed = listed.ok().filter(|listed| listed.status.success());
    let (members, Some(listed)) = (members, listed) else {
        return writeln!(
            err,
            "xtask guides: git cannot list the files — fix: Run it in the repository."
        )
        .map(|()| UNJUDGED);
    };
    let members = match members {
        Ok(members) => members,
        Err(error) => {
            return writeln!(err, "xtask guides: `members.toml` has no table `[guides]` of its form: {error} — fix: Write the table as its comment says.").map(|()| UNJUDGED);
        }
    };
    let listed = String::from_utf8_lossy(&listed.stdout).into_owned();
    let files: Vec<&str> = listed
        .split('\0')
        .filter(|file| Path::new(file).is_file())
        .collect();
    let mut faults = Vec::new();
    for file in files.iter().filter(|file| markdown(file)) {
        faults.extend(links(
            file,
            &std::fs::read_to_string(file).unwrap_or_default(),
        ));
    }
    faults.extend(budgets(&members.guides, &files));
    faults.extend(held(&members, &files));
    for fault in &faults {
        writeln!(out, "[ERROR] {fault}")?;
    }
    Ok(u8::from(!faults.is_empty()))
}

/// Returns a fault for each relative link of `text`, the file `file`, that leads to no file or to no heading.
fn links(file: &str, text: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let mut fenced = false;
    for (number, line) in text.lines().enumerate() {
        fenced ^= line.trim_start().starts_with("```");
        for target in line.split("](").skip(1).filter(|_| !fenced) {
            let target = target.split([')', ' ']).next().unwrap_or_default();
            if target.contains("://") || target.starts_with("mailto:") {
                continue;
            }
            let (path, anchor) = target.split_once('#').unwrap_or((target, ""));
            let to = if path.is_empty() {
                file.to_owned()
            } else {
                joined(file, path)
            };
            let why = if !Path::new(&to).exists() {
                Some(format!("`{target}` leads to no file"))
            } else if !anchor.is_empty() && !headings(&to).contains(anchor) {
                Some(format!("`{target}` leads to no heading of `{to}`"))
            } else {
                None
            };
            faults.extend(why.map(|why| format!("{file}:{}: {why}", number + 1)));
        }
    }
    faults
}

/// Returns the anchors of the headings of the Markdown file `file`, as GitHub makes them.
fn headings(file: &str) -> BTreeSet<String> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let titles = text
        .lines()
        .filter_map(|line| line.strip_prefix('#'))
        .map(|title| title.trim_start_matches('#').trim());
    let anchor = |title: &str| {
        let lower = title.to_lowercase();
        let kept = lower
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'));
        kept.map(|c| if c == ' ' { '-' } else { c }).collect()
    };
    titles.map(anchor).collect()
}

/// Returns the path that `path`, written in `file`, names from the repository's root.
fn joined(file: &str, path: &str) -> String {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// Returns the kind of the guide `file`, which holds `text`, or none where it is no guide.
fn kind<'a>(budgets: &'a Budgets, file: &str, text: &str) -> Option<&'a Kind> {
    let language = text.lines().any(|line| line == "## Language");
    budgets
        .kind
        .iter()
        .find(|kind| meets(&kind.file, file) && (language || !kind.language))
}

/// Returns whether the path `file` meets the pattern `pattern`.
fn meets(pattern: &str, file: &str) -> bool {
    match (pattern.split_once('/'), file.split_once('/')) {
        (Some(("**", rest)), _) => {
            meets(rest, file)
                || file
                    .split_once('/')
                    .is_some_and(|(_, file)| meets(pattern, file))
        }
        (Some((part, rest)), Some((name, file))) => matched(part, name) && meets(rest, file),
        (None, None) => matched(pattern, file),
        _ => false,
    }
}

/// Returns whether one part of a path meets one part of a pattern.
fn matched(part: &str, name: &str) -> bool {
    part.strip_prefix('*')
        .map_or(part == name, |end| name.ends_with(end))
}

/// Returns a fault for each guide over its kind's budget, and for each chain of hubs over the chain's.
fn budgets(budgets: &Budgets, files: &[&str]) -> Vec<String> {
    let mut faults = Vec::new();
    let over = |budget: &Budget, text: &str, what: &str| {
        let counted = [
            (budget.lines, text.lines().count(), "lines"),
            (
                Some(budget.tokens),
                text.chars().count().div_ceil(4),
                "tokens",
            ),
            (budget.bytes, text.len(), "bytes"),
        ];
        counted
            .into_iter()
            .filter_map(|(most, held, unit)| Some((most?, held, unit)))
            .filter(|(most, held, _)| held > most)
            .map(|(most, held, unit)| format!("{what} holds {held} {unit}, and may hold {most}"))
            .collect::<Vec<_>>()
    };
    for file in files {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        if let Some(kind) = kind(budgets, file, &text) {
            faults.extend(
                over(&kind.budget, &text, &format!("the {}", kind.name))
                    .into_iter()
                    .map(|why| format!("{file}:1: {why}")),
            );
        }
        if file.ends_with("AGENTS.md") && *file != "AGENTS.md" {
            let above = Path::new(file)
                .ancestors()
                .skip(2)
                .map(|folder| folder.join("AGENTS.md"));
            let chain: String = above
                .filter_map(|hub| std::fs::read_to_string(hub).ok())
                .chain([text])
                .collect();
            faults.extend(
                over(&budgets.chain, &chain, "with the hubs above it, it")
                    .into_iter()
                    .map(|why| format!("{file}:1: {why}")),
            );
        }
    }
    faults
}

/// Returns a fault for each name in backticks that a guide gives after "held by", in the same sentence, that holds nothing: a rule of ours that has no file, a path that is not there, and a name that is no check and that no file of the repository but a guide holds. A tool's rule is read by its prefix alone.
fn held(members: &Members, files: &[&str]) -> Vec<String> {
    let checks: BTreeSet<&str> = members
        .member
        .values()
        .filter_map(|member| member.get("check")?.as_table())
        .flat_map(|checks| checks.keys().map(String::as_str))
        .collect();
    let code: String = files
        .iter()
        .filter(|file| !markdown(file))
        .filter_map(|file| std::fs::read_to_string(file).ok())
        .collect();
    // A name after `check ` is the name of a check; any other is read by its form.
    let holds = |before: &str, name: &str| match name.strip_prefix("ast-grep/") {
        _ if before.ends_with("check ") || before.ends_with("checks ") => checks.contains(name),
        Some(rule) => std::fs::read_dir("tools/xtask/rules")
            .into_iter()
            .flatten()
            .flatten()
            .any(|file| {
                file.file_name()
                    .to_string_lossy()
                    .starts_with(&format!("{rule}."))
            }),
        None if TOOLS.iter().any(|tool| name.starts_with(tool)) => true,
        None if name.contains('/') => Path::new(name).exists(),
        None => code.contains(name),
    };
    let mut faults = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        if kind(&members.guides, file, &text).is_some() {
            for (number, line) in text.lines().enumerate() {
                let lower = line.to_lowercase();
                for (at, _) in lower.match_indices("held by") {
                    let said = line.get(at..).unwrap_or_default();
                    let said = said.split(". ").next().unwrap_or(said);
                    let parts: Vec<&str> = said.split('`').collect();
                    let names = parts
                        .chunks(2)
                        .filter_map(|pair| Some((*pair.first()?, *pair.get(1)?)));
                    for (_, name) in names.filter(|(before, name)| !holds(before, name)) {
                        faults.push(format!("{file}:{}: `{name}` is held by nothing: no check, rule, path or file of code names it", number + 1));
                    }
                }
            }
        }
    }
    faults
}

/// Returns whether `file` is a Markdown file.
fn markdown(file: &str) -> bool {
    Path::new(file).extension().is_some_and(|end| end == "md")
}
