// SPDX-License-Identifier: Apache-2.0
//! The guides: each link of a Markdown file leads somewhere, each guide keeps to its budget, and each name that a guide gives after "held by" is something that holds. The budgets are the table `[guides]` of `members.toml`. A fault is a line `[ERROR] <path>:<line>: <what>`, the form that `members.toml` calls `cases`.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use crate::UNJUDGED;

mod held;
pub(crate) mod words;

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

/// A relative link of a line of Markdown.
struct Link {
    /// Its target, as the line writes it.
    target: String,
    /// The path of its target, decoded: empty where it leads to a heading of its own file.
    path: String,
    /// The anchor of the heading that it leads to: empty where it leads to a file alone.
    anchor: String,
}

impl Link {
    /// Returns the file that the link leads to, from the repository's root, where the file `file` holds it.
    fn to(&self, file: &str) -> String {
        if self.path.is_empty() {
            file.to_owned()
        } else {
            joined(file, &self.path)
        }
    }
}

/// Returns each relative link of `line`, outside inline code. A link to a page outside, by `://`, or to a mail address is none.
fn relative(line: &str) -> Vec<Link> {
    // Inline code is no link.
    let line: String = line.split('`').step_by(2).collect();
    let targets = line.split("](").skip(1);
    let targets = targets.map(|target| target.split([')', ' ']).next().unwrap_or_default());
    let targets =
        targets.filter(|target| !target.contains("://") && !target.starts_with("mailto:"));
    targets
        .map(|target| {
            let (path, anchor) = target.split_once('#').unwrap_or((target, ""));
            Link {
                target: target.to_owned(),
                path: decoded(path),
                anchor: anchor.to_owned(),
            }
        })
        .collect()
}

/// Returns a fault for each relative link of `text`, the file `file`, that leads to no file or to no heading.
fn links(file: &str, text: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let mut fenced = false;
    for (number, line) in text.lines().enumerate() {
        fenced ^= fence(line);
        for link in relative(line).into_iter().filter(|_| !fenced) {
            let to = link.to(file);
            let why = if !Path::new(&to).exists() {
                Some(format!("`{}` leads to no file", link.target))
            } else if !link.anchor.is_empty() && !headings(&to).contains(&link.anchor) {
                Some(format!("`{}` leads to no heading of `{to}`", link.target))
            } else {
                None
            };
            faults.extend(why.map(|why| format!("{file}:{}: {why}", number + 1)));
        }
    }
    faults
}

/// Returns the anchors of the headings of the Markdown file `file`, outside fenced blocks, as GitHub makes them: a heading said again takes `-1`, then `-2`.
fn headings(file: &str) -> BTreeSet<String> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut fenced = false;
    let mut anchors = BTreeSet::new();
    for line in text.lines() {
        fenced ^= fence(line);
        let Some(title) = line.strip_prefix('#').filter(|_| !fenced) else {
            continue;
        };
        let lower = title.trim_start_matches('#').trim().to_lowercase();
        let kept = lower
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'));
        let anchor: String = kept.map(|c| if c == ' ' { '-' } else { c }).collect();
        let mut again = (0..).map(|n| {
            if n == 0 {
                anchor.clone()
            } else {
                format!("{anchor}-{n}")
            }
        });
        let free = again.find(|one| !anchors.contains(one));
        anchors.extend(free);
    }
    anchors
}

/// Returns `path` with each `%` and two hexadecimal digits read as the byte they name.
fn decoded(path: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = path.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let two = after.get(..2).and_then(|two| std::str::from_utf8(two).ok());
        let byte = two.and_then(|two| u8::from_str_radix(two, 16).ok());
        if let Some(byte) = byte.filter(|_| first == b'%') {
            bytes.push(byte);
            rest = after.get(2..).unwrap_or_default();
        } else {
            bytes.push(first);
            rest = after;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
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

/// Returns a fault for each name after "held by" in a guide that holds nothing.
fn held(members: &Members, files: &[&str]) -> Vec<String> {
    let checks = members
        .member
        .values()
        .filter_map(|member| member.get("check")?.as_table());
    let checks = checks.flat_map(|checks| checks.keys().cloned()).collect();
    let holders = held::Holders::new(files, checks);
    let mut faults = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        if kind(&members.guides, file, &text).is_some() {
            faults.extend(held::faults(file, &text, &holders));
        }
    }
    faults
}

/// Returns whether `line` opens or closes a fenced block.
fn fence(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("```") || line.starts_with("~~~")
}

/// Returns whether `file` is a Markdown file.
fn markdown(file: &str) -> bool {
    Path::new(file).extension().is_some_and(|end| end == "md")
}
