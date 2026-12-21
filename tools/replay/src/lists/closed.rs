// SPDX-License-Identifier: Apache-2.0
//! `closed.toml`: each row of the recorded lists that a change closes, by its kind and its id, and what holds it. An entry is a table `[[closed]]` that names the kind of its rows in `kind`, their ids in `ids`, and one holder:
//!
//! - `file`: a file of the repository, from its root, and no link; with `section`, where the file is a page (`.md`) and a section of it holds the rows, a heading of it: a line that opens with one to six `#` and a space, outside a fence; a fence opens at a line whose first marks, after its indentation, are three or more backticks or tildes, and closes at a line that, after its indentation, opens with a run of at least as many of the same mark, and holds nothing after that run but white space;
//! - `test`: a test, by its name, in Rust or in Python, as `tests` finds one: a test is found by its lines: a line `#[test]`, or one of an attribute that ends in `::test]`, with a trailing `//` comment cut, and the next line that opens with `fn`, after `pub`, `pub(…)`, `async`, `unsafe` or `const`, which ends the mark whether or not a name can be read from it; or a line `def test_…` or `async def test_…` in a file `test_*.py`. A comment or a string that spans lines is read as code. No row is held by a TypeScript test yet: that form is added in the change whose row needs one;
//! - `dropped`: why the rows were dropped, for rows of explanations alone.
//!
//! A row is closed once, by an entry that names a row of its list.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

use serde::Deserialize;
use toml::Spanned;

use crate::finding::Finding;
use crate::folder::Unjudged;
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
    closed: Vec<Spanned<WrittenEntry>>,
}

/// One entry, as the file writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenEntry {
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
pub(crate) struct Entry {
    /// Its line in the list.
    line: usize,
    /// The kind of its rows.
    pub(crate) kind: String,
    /// Their ids, each with its line.
    pub(crate) ids: Vec<(String, usize)>,
    /// What holds them.
    pub(crate) holder: Holder,
}

/// What puts an entry of the list out of its form: what is wrong with it, in words.
struct NotAnEntry(String);

/// Returns the entries of the list of the folder `root` whose form holds, and a finding for each that is wrong. A list that is not UTF-8 is one finding, at the line of its first byte that no UTF-8 text holds, and no entry.
///
/// # Errors
///
/// Where the list is there and cannot be read.
pub(crate) fn read(root: &Path) -> Result<(Vec<Entry>, Vec<Finding>), Unjudged> {
    let path = root.join(NAME);
    let file = path.to_string_lossy().into_owned();
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        // A list that is not there is the folder's finding.
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(Unjudged::Unreadable(file, error)),
    };
    let mut findings = Vec::new();
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            let good = error.as_bytes().get(..error.utf8_error().valid_up_to());
            let ends = good
                .unwrap_or_default()
                .iter()
                .filter(|byte| **byte == b'\n');
            let what = "the line holds a byte that no UTF-8 text holds".to_owned();
            findings.push(finding(&file, ends.count() + 1, what));
            return Ok((Vec::new(), findings));
        }
    };
    let mut found = |line: usize, what: String| findings.push(finding(&file, line, what));
    let written = match toml::from_str::<Written>(&text) {
        Ok(written) => written,
        Err(error) => {
            let line = error.span().map_or(1, |span| line_at(&text, span.start));
            found(
                line,
                format!("it is not a list of entries: {}", error.message()),
            );
            return Ok((Vec::new(), findings));
        }
    };
    let mut entries = Vec::new();
    for entry in written.closed {
        let line = line_at(&text, entry.span().start);
        let entry = entry.into_inner();
        match holder(&entry) {
            Ok(holder) => entries.push(Entry {
                line,
                ids: entry
                    .ids
                    .iter()
                    .map(|id| (id.get_ref().clone(), line_at(&text, id.span().start)))
                    .collect(),
                kind: entry.kind,
                holder,
            }),
            Err(NotAnEntry(what)) => found(line, what),
        }
    }
    Ok((entries, findings))
}

/// Returns what holds the rows of `entry`, or what puts it out of its form.
fn holder(entry: &WrittenEntry) -> Result<Holder, NotAnEntry> {
    let refuse = |what: String| Err(NotAnEntry(what));
    let kind = &entry.kind;
    let Some(list) = rows::list_of(kind) else {
        return refuse(format!("`{kind}` is no kind of row: {}", rows::kinds()));
    };
    if entry.ids.is_empty() {
        return refuse("the entry names no row".to_owned());
    }
    let named = [&entry.file, &entry.test, &entry.dropped];
    if named.iter().filter(|holder| holder.is_some()).count() != 1 {
        return refuse("the entry names no holder, or more than one: it names one of `file`, `test` and `dropped`".to_owned());
    }
    if [&entry.file, &entry.section, &entry.test, &entry.dropped]
        .iter()
        .any(|text| text.as_ref().is_some_and(|text| text.trim().is_empty()))
    {
        return refuse("a text of the entry is empty".to_owned());
    }
    match (&entry.file, &entry.section, &entry.test, &entry.dropped) {
        (Some(path), Some(_), _, _) if !ends_in(path, "md") => refuse(format!(
            "its `section` names a heading of a page, and `{path}` is no page: a page ends in `.md`"
        )),
        (Some(path), section, _, _) => Ok(Holder::File {
            path: path.clone(),
            section: section.clone(),
        }),
        (None, Some(_), _, _) => refuse("`section` stands without `file`".to_owned()),
        (None, None, Some(test), _) if !is_name(test) => refuse(format!(
            "its `test` `{test}` is no name of a test: a name is ASCII letters, digits and `_`, and starts with no digit"
        )),
        (None, None, Some(test), _) => Ok(Holder::Test(test.clone())),
        (None, None, None, Some(_)) if list == List::Capabilities => refuse(format!(
            "a row of the kind `{kind}` is a capability, which is held by a file or a test, and never dropped"
        )),
        (None, None, None, Some(why)) => Ok(Holder::Dropped(why.clone())),
        (None, None, None, None) => refuse("the entry names no holder".to_owned()),
    }
}

/// Returns whether the file `path` ends in `.` and `extension`, as written.
fn ends_in(path: &str, extension: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|written| written == extension)
}

/// Returns whether `text` is a name that code can define: ASCII letters, digits and `_`, starting with no digit.
fn is_name(text: &str) -> bool {
    text.chars()
        .next()
        .is_some_and(|first| !first.is_ascii_digit())
        && text
            .chars()
            .all(|each| each.is_ascii_alphanumeric() || each == '_')
}

/// Returns a finding for each row that an entry names and its list lacks, that is closed twice, or whose holder the repository lacks.
pub(crate) fn check(
    root: &Path,
    entries: &[Entry],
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
    let tested = entries
        .iter()
        .any(|entry| matches!(entry.holder, Holder::Test(_)));
    // Read once, and only where a test holds a row.
    let tests = if tested {
        tests(repository)
    } else {
        BTreeSet::new()
    };
    let mut closed_at = BTreeMap::new();
    for entry in entries {
        for (id, line) in &entry.ids {
            let key = (entry.kind.as_str(), id.as_str());
            if !rows.contains_key(&key) {
                let list = rows::list_of(&entry.kind).map_or("", List::file);
                let what = format!("`{} {id}` names no row of `{list}`", entry.kind);
                findings.push(finding(&file, *line, what));
            } else if let Some(first) = closed_at.insert(key, *line) {
                let what = format!(
                    "the row `{} {id}` is closed on line {first} too",
                    entry.kind
                );
                findings.push(finding(&file, *line, what));
            }
        }
        if let Some(what) = lacking(&entry.holder, repository, &tests) {
            findings.push(finding(&file, entry.line, what));
        }
    }
    findings
}

/// Returns what the repository, whose tests are `tests`, lacks of `holder`, where it lacks it.
fn lacking(holder: &Holder, repository: &Repository, tests: &BTreeSet<String>) -> Option<String> {
    match holder {
        Holder::File { path, section } => {
            if !repository.files.contains(path) {
                return Some(format!("`{path}` is no file of the repository"));
            }
            let whole = repository.top.join(path);
            if fs::symlink_metadata(&whole).is_ok_and(|held| held.file_type().is_symlink()) {
                return Some(format!(
                    "`{path}` is a link, and a holder is a file of the repository itself"
                ));
            }
            let section = section.as_ref()?;
            let text = fs::read_to_string(whole).unwrap_or_default();
            let headed = headings(&text).any(|heading| heading == section.as_str());
            (!headed).then(|| format!("`{path}` has no heading `{section}`"))
        }
        Holder::Test(name) => (!tests.contains(name)).then(|| {
            format!(
                "no test of the repository is named `{name}`: a Rust `fn` under `#[test]`, or a Python `def test_…` or `async def test_…` in a file `test_*.py`"
            )
        }),
        Holder::Dropped(_) => None,
    }
}

/// Returns the headings of a page, each without its `#`: a line that opens with one to six `#` and a space, outside a fence; a fence opens at a line whose first marks, after its indentation, are three or more backticks or tildes, and closes at a line that, after its indentation, opens with a run of at least as many of the same mark, and holds nothing after that run but white space.
fn headings(text: &str) -> impl Iterator<Item = &str> {
    let mut fence: Option<(char, usize)> = None;
    text.lines().filter_map(move |line| {
        let start = line.trim_start();
        let run = |mark: char| start.chars().take_while(|each| *each == mark).count();
        if let Some((mark, length)) = fence {
            if run(mark) >= length && start.trim_end().chars().all(|each| each == mark) {
                fence = None;
            }
            return None;
        }
        if let Some(mark) = ['`', '~'].into_iter().find(|mark| run(*mark) >= 3) {
            fence = Some((mark, run(mark)));
            return None;
        }
        let title = line.trim_start_matches('#');
        if !(1..=6).contains(&(line.len() - title.len())) {
            return None;
        }
        title.strip_prefix(' ').map(str::trim)
    })
}

/// Returns the name of each test of the repository, found by the lines of its Rust files and of its Python files named `test_*.py`: a test is found by its lines: a line `#[test]`, or one of an attribute that ends in `::test]`, with a trailing `//` comment cut, and the next line that opens with `fn`, after `pub`, `pub(…)`, `async`, `unsafe` or `const`, which ends the mark whether or not a name can be read from it; or a line `def test_…` or `async def test_…` in a file `test_*.py`. A comment or a string that spans lines is read as code.
fn tests(repository: &Repository) -> BTreeSet<String> {
    let mut tests = BTreeSet::new();
    for file in &repository.files {
        let base = file.rsplit('/').next().unwrap_or(file);
        let python = base.starts_with("test_") && ends_in(file, "py");
        if !python && !ends_in(file, "rs") {
            continue;
        }
        let Ok(text) = fs::read_to_string(repository.top.join(file)) else {
            continue;
        };
        if python {
            python_tests(&text, &mut tests);
        } else {
            rust_tests(&text, &mut tests);
        }
    }
    tests
}

/// Adds to `tests` the name of each `fn` of a Rust file's `text` that a test's attribute marks: after a line `#[test]`, or one of an attribute that ends in `::test]`, a trailing `//` comment cut, the next line that opens with `fn`. That line ends the mark whether or not a name can be read from it, and no line between them is read.
fn rust_tests(text: &str, tests: &mut BTreeSet<String>) {
    let qualifiers = ["pub", "async", "unsafe", "const"];
    let mut marked = false;
    for line in text.lines().map(str::trim) {
        let code = line
            .split_once("//")
            .map_or(line, |(code, _)| code)
            .trim_end();
        if code == "#[test]" || (code.starts_with("#[") && code.ends_with("::test]")) {
            marked = true;
        } else if marked && let Some(rest) = opening(line, &qualifiers, "fn") {
            if let Some(name) = named(rest, '<') {
                tests.insert(name.to_owned());
            }
            marked = false;
        }
    }
}

/// Adds to `tests` the name of each `def` or `async def` of a Python file's `text` whose name starts with `test_`.
fn python_tests(text: &str, tests: &mut BTreeSet<String>) {
    for line in text.lines().map(str::trim) {
        if let Some(name) = opening(line, &["async"], "def").and_then(|rest| named(rest, '('))
            && name.starts_with("test_")
        {
            tests.insert(name.to_owned());
        }
    }
}

/// Returns what follows the word `keyword` and a space in `line`, where all that stands before the word is of `qualifiers`, or a `pub(…)`; none where the line does not open so.
fn opening<'a>(line: &'a str, qualifiers: &[&str], keyword: &str) -> Option<&'a str> {
    let mut rest = line;
    while let Some(after) = qualifiers
        .iter()
        .find_map(|qualifier| rest.strip_prefix(qualifier)?.strip_prefix(' '))
        .or_else(|| Some(rest.strip_prefix("pub(")?.split_once(") ")?.1))
    {
        rest = after;
    }
    rest.strip_prefix(keyword)?.strip_prefix(' ')
}

/// Returns the name that `rest` opens with, where it is followed by `(` or `opens`.
fn named(rest: &str, opens: char) -> Option<&str> {
    let end = rest.find(|each: char| !(each.is_ascii_alphanumeric() || each == '_'))?;
    let (name, after) = rest.split_at(end);
    (!name.is_empty() && (after.starts_with('(') || after.starts_with(opens))).then_some(name)
}

/// Returns each closed row, by its kind and its id, with what holds it: where a row is closed twice, the first.
pub(crate) fn held(entries: &[Entry]) -> BTreeMap<(&str, &str), &Holder> {
    let mut held = BTreeMap::new();
    for entry in entries {
        for (id, _) in &entry.ids {
            held.entry((entry.kind.as_str(), id.as_str()))
                .or_insert(&entry.holder);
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
        fix: "Write each entry as a table `[[closed]]` that names a kind of row in `kind`, ids of that kind's list in `ids`, each once in the file, and one holder that the repository holds: `file`, with `section` on a page or none; `test`, a Rust or Python test by its name; or, for rows of explanations alone, `dropped` with the reason.".to_owned(),
    }
}
