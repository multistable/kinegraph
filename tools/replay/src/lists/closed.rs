// SPDX-License-Identifier: Apache-2.0
//! `closed.toml`: each row of the recorded lists that a change closes, by its kind and its id, and what holds it. An entry is a table `[[closed]]` that names the kind of its rows in `kind`, their ids in `ids`, and one holder:
//!
//! - `file`: a file of the repository, from its root; with `section`, a heading of it, where a section of a page holds the rows;
//! - `test`: a test, by the name that a file of code of the repository defines it by, after `fn`, `def` or `function`;
//! - `dropped`: why the rows were dropped, for rows of explanations alone.
//!
//! A row is closed once, by an entry that names a row of its list.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use toml::Spanned;

use crate::finding::Finding;
use crate::git::Repository;
use crate::lists::line_at;
use crate::rows::{self, List, Listed};

/// The list's file, in the folder.
pub(crate) const NAME: &str = "closed.toml";

/// The list, as its file writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    /// Its entries.
    #[serde(default)]
    closed: Vec<Spanned<Entry>>,
}

/// One entry, as the file writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    /// The kind of its rows.
    kind: String,
    /// Their ids.
    ids: Vec<Spanned<String>>,
    /// A file that holds them.
    file: Option<String>,
    /// The heading of the section of `file` that holds them.
    section: Option<String>,
    /// A test that holds them.
    test: Option<String>,
    /// Why they were dropped.
    dropped: Option<String>,
}

/// What holds a closed row.
pub(crate) enum Holder {
    /// A file of the repository, or a section of it.
    File {
        /// Its path, from the repository's root.
        path: String,
        /// The heading of the section that holds the row.
        section: Option<String>,
    },
    /// A test, by its name.
    Test(String),
    /// The reason the row was dropped.
    Dropped(String),
}

/// One entry whose form holds.
pub(crate) struct Closure {
    /// Its line in the list.
    line: usize,
    /// The kind of its rows.
    pub(crate) kind: String,
    /// Their ids, each with its line.
    pub(crate) ids: Vec<(String, usize)>,
    /// What holds them.
    pub(crate) holder: Holder,
}

/// Returns the entries of the list of the folder `root` whose form holds, and a finding for each that is wrong.
pub(crate) fn read(root: &Path) -> (Vec<Closure>, Vec<Finding>) {
    let path = root.join(NAME);
    let file = path.to_string_lossy().into_owned();
    // A list that is not there is the folder's finding.
    let text = fs::read_to_string(&path).unwrap_or_default();
    let mut findings = Vec::new();
    let mut found = |line: usize, what: String| findings.push(finding(&file, line, what));
    let written = match toml::from_str::<Written>(&text) {
        Ok(written) => written,
        Err(error) => {
            let line = error.span().map_or(1, |span| line_at(&text, span.start));
            found(
                line,
                format!("it is not a list of closures: {}", error.message()),
            );
            return (Vec::new(), findings);
        }
    };
    let mut closures = Vec::new();
    for entry in written.closed {
        let line = line_at(&text, entry.span().start);
        let entry = entry.into_inner();
        match holder(&entry) {
            Ok(holder) => closures.push(Closure {
                line,
                ids: entry
                    .ids
                    .iter()
                    .map(|id| (id.get_ref().clone(), line_at(&text, id.span().start)))
                    .collect(),
                kind: entry.kind,
                holder,
            }),
            Err(what) => found(line, what),
        }
    }
    (closures, findings)
}

/// Returns what holds the rows of `entry`, or what is wrong with its form.
fn holder(entry: &Entry) -> Result<Holder, String> {
    let kind = &entry.kind;
    let Some(list) = rows::list_of(kind) else {
        return Err(format!("`{kind}` is no kind of row"));
    };
    if entry.ids.is_empty() {
        return Err("the entry names no row".to_owned());
    }
    let named = [&entry.file, &entry.test, &entry.dropped];
    if named.iter().filter(|holder| holder.is_some()).count() != 1 {
        return Err("the entry names no holder, or more than one: it names one of `file`, `test` and `dropped`".to_owned());
    }
    if [&entry.file, &entry.section, &entry.test, &entry.dropped]
        .iter()
        .any(|text| text.as_ref().is_some_and(|text| text.trim().is_empty()))
    {
        return Err("a text of the entry is empty".to_owned());
    }
    match (&entry.file, &entry.section, &entry.test, &entry.dropped) {
        (Some(path), section, _, _) => Ok(Holder::File {
            path: path.clone(),
            section: section.clone(),
        }),
        (None, Some(_), _, _) => Err("`section` stands without `file`".to_owned()),
        (None, None, Some(test), _) => Ok(Holder::Test(test.clone())),
        (None, None, None, Some(_)) if list == List::Capabilities => Err(format!(
            "a row of the kind `{kind}` is a capability, which is held by a file or a test, and never dropped"
        )),
        (None, None, None, Some(why)) => Ok(Holder::Dropped(why.clone())),
        (None, None, None, None) => Err("the entry names no holder".to_owned()),
    }
}

/// Returns a finding for each row that a closure names and its list lacks, that is closed twice, or whose holder the repository lacks.
pub(crate) fn check(
    root: &Path,
    closures: &[Closure],
    listed: &[Listed],
    repository: &Repository,
) -> Vec<Finding> {
    let file = root.join(NAME).to_string_lossy().into_owned();
    let mut findings = Vec::new();
    let rows: BTreeMap<(&str, &str), List> = listed
        .iter()
        .flat_map(|listed| {
            listed
                .rows
                .iter()
                .map(|row| ((row.kind.as_str(), row.id.as_str()), listed.list))
        })
        .collect();
    let tested = closures
        .iter()
        .any(|closure| matches!(closure.holder, Holder::Test(_)));
    // Read once, and only where a test holds a row.
    let code = if tested {
        code(repository)
    } else {
        String::new()
    };
    let mut closed_at = BTreeMap::new();
    for closure in closures {
        for (id, line) in &closure.ids {
            let key = (closure.kind.as_str(), id.as_str());
            if !rows.contains_key(&key) {
                let list = rows::list_of(&closure.kind).map_or("", List::file);
                let what = format!("`{} {id}` names no row of `{list}`", closure.kind);
                findings.push(finding(&file, *line, what));
            } else if let Some(first) = closed_at.insert(key, *line) {
                let what = format!(
                    "the row `{} {id}` is closed on line {first} too",
                    closure.kind
                );
                findings.push(finding(&file, *line, what));
            }
        }
        if let Some(what) = lacking(&closure.holder, repository, &code) {
            findings.push(finding(&file, closure.line, what));
        }
    }
    findings
}

/// Returns what the repository, whose files of code hold `code`, lacks of `holder`, where it lacks it.
fn lacking(holder: &Holder, repository: &Repository, code: &str) -> Option<String> {
    match holder {
        Holder::File { path, section } => {
            if !repository.files.contains(path) {
                return Some(format!("`{path}` is no file of the repository"));
            }
            let section = section.as_ref()?;
            let text = fs::read_to_string(repository.top.join(path)).unwrap_or_default();
            let headed = text.lines().any(|line| {
                let text = line.trim_start_matches('#');
                (1..=6).contains(&(line.len() - text.len()))
                    && text.strip_prefix(' ').map(str::trim) == Some(section.as_str())
            });
            (!headed).then(|| format!("`{path}` has no heading `{section}`"))
        }
        Holder::Test(name) => {
            let defined = ["fn", "def", "function"]
                .iter()
                .any(|word| bounded(code, &format!("{word} {name}")));
            (!defined)
                .then(|| format!("no file of code of the repository defines the test `{name}`"))
        }
        Holder::Dropped(_) => None,
    }
}

/// Returns the files of code of the repository, whole, one after the other.
fn code(repository: &Repository) -> String {
    let code = repository.files.iter().filter(|file| {
        [".rs", ".py", ".ts", ".tsx"]
            .iter()
            .any(|end| file.ends_with(end))
    });
    code.filter_map(|file| fs::read_to_string(repository.top.join(file)).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Returns whether `text` holds `name` with no letter, digit or `_` on either side.
fn bounded(text: &str, name: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    text.match_indices(name).any(|(at, _)| {
        let before = text.get(..at).and_then(|before| before.chars().next_back());
        let after = text
            .get(at + name.len()..)
            .and_then(|after| after.chars().next());
        !word(before) && !word(after)
    })
}

/// Returns each closed row, by its kind and its id, with what holds it: where a row is closed twice, the first.
pub(crate) fn held(closures: &[Closure]) -> BTreeMap<(&str, &str), &Holder> {
    let mut held = BTreeMap::new();
    for closure in closures {
        for (id, _) in &closure.ids {
            held.entry((closure.kind.as_str(), id.as_str()))
                .or_insert(&closure.holder);
        }
    }
    held
}

/// Returns a finding of the list at `line`.
fn finding(file: &str, line: usize, what: String) -> Finding {
    Finding {
        rule: "closed",
        file: file.to_owned(),
        line,
        what,
        fix: "Write each entry as a table `[[closed]]` that names a kind of row in `kind`, ids of that kind's list in `ids`, each once in the file, and one holder that the repository holds: `file`, with `section` or none; `test`; or, for rows of explanations alone, `dropped` with the reason.".to_owned(),
    }
}
