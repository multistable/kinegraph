// SPDX-License-Identifier: Apache-2.0
//! The folder that the referee judges: the vector files under `vectors/`, one for each set, the three lists beside them, and the recorded lists under `lists/`, which `rows.rs` reads.
//!
//! Every case under `vectors/` is read, and a line that is no case is a finding, never passed over: a reader that skipped one would judge fewer cases than the folder holds and say nothing.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use crate::case::{self, Case};
use crate::finding::Finding;
use crate::rows::List;

/// The lists that the folder holds beside its vectors, even where they are empty.
pub(crate) const LISTS: [&str; 3] = ["passed.txt", "differences.toml", "closed.toml"];

/// A case, with the line that holds it.
pub(crate) struct Recorded {
    /// The case.
    pub(crate) case: Case,
    /// Its vector file, from where the program was run.
    pub(crate) file: String,
    /// Its line, from 1.
    pub(crate) line: usize,
}

/// What a folder holds, and what is wrong with it.
pub(crate) struct Read {
    /// Every case that a line holds, in the order of the files' names and then of their lines.
    pub(crate) cases: Vec<Recorded>,
    /// Each fault, in the order in which it was met.
    pub(crate) findings: Vec<Finding>,
}

/// Why the folder could not be judged.
pub(crate) enum Unjudged {
    /// It is not there.
    Absent(String),
    /// A file of it could not be read.
    Unreadable(String, io::Error),
    /// Git could not say what a list held at the base.
    Base(String),
    /// Git could not say which files the repository holds.
    Repository(String),
    /// A list or a table could not be written, or a table taken out.
    Unwritable(String, io::Error),
}

impl std::fmt::Display for Unjudged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Absent(path) => write!(f, "the folder `{path}` is not there"),
            Self::Unreadable(path, error) => write!(f, "`{path}` could not be read: {error}"),
            Self::Base(said) => write!(f, "what the lists held at the base is not known: {said}"),
            Self::Repository(said) => {
                write!(
                    f,
                    "the files that the repository holds are not known: {said}"
                )
            }
            Self::Unwritable(path, error) => write!(f, "`{path}` could not be written: {error}"),
        }
    }
}

/// Returns what the folder `root` holds.
pub(crate) fn read(root: &Path) -> Result<Read, Unjudged> {
    let name = |path: &Path| path.to_string_lossy().into_owned();
    if !root.is_dir() {
        return Err(Unjudged::Absent(name(root)));
    }
    let mut read = Read {
        cases: Vec::new(),
        findings: Vec::new(),
    };
    for list in LISTS {
        if !root.join(list).is_file() {
            read.findings.push(Finding {
                rule: "lists",
                file: name(&root.join(list)),
                line: 1,
                what: format!("the folder lacks its list `{list}`"),
                fix: format!(
                    "Add `{list}`: the folder holds each of {}, even where it is empty.",
                    LISTS.join(", ")
                ),
            });
        }
    }
    stray(root, &mut read.findings)?;
    let vectors = root.join("vectors");
    if !vectors.exists() {
        return Ok(read);
    }
    let found =
        fs::read_dir(&vectors).map_err(|error| Unjudged::Unreadable(name(&vectors), error))?;
    let mut files = BTreeMap::new();
    for each in found {
        let path = each
            .map_err(|error| Unjudged::Unreadable(name(&vectors), error))?
            .path();
        let file = path
            .file_name()
            .map_or_else(String::new, |file| file.to_string_lossy().into_owned());
        match case::set_of_file(&file).filter(|_| path.is_file()) {
            Some(set) => {
                files.insert(file, (set, path));
            }
            None => read.findings.push(Finding {
                rule: "vectors",
                file: name(&path),
                line: 1,
                what: "it is no vector file, so no case of it would be read".to_owned(),
                fix: format!("Take it out of `vectors/`, which holds a file `<number>-<set>.jsonl` for each set alone, the sets being {}.", case::SETS.join(", ")),
            }),
        }
    }
    for (set, path) in files.values() {
        let bytes = fs::read(path).map_err(|error| Unjudged::Unreadable(name(path), error))?;
        // What is not UTF-8 is read as U+FFFD, which no line may hold, so it is refused at its line.
        lines(
            &name(path),
            *set,
            &String::from_utf8_lossy(&bytes),
            &mut read,
        );
    }
    Ok(read)
}

/// Adds to `findings` each file of `lists/` that is neither recorded list, since no row of it would be read.
///
/// # Errors
///
/// Where `lists/` is there and cannot be read.
fn stray(root: &Path, findings: &mut Vec<Finding>) -> Result<(), Unjudged> {
    let lists = root.join("lists");
    if !lists.exists() {
        return Ok(());
    }
    let name = || lists.to_string_lossy().into_owned();
    let found = fs::read_dir(&lists).map_err(|error| Unjudged::Unreadable(name(), error))?;
    for each in found {
        let path = each
            .map_err(|error| Unjudged::Unreadable(name(), error))?
            .path();
        let listed = List::ALL
            .iter()
            .any(|list| root.join(list.file()) == path && path.is_file());
        if !listed {
            findings.push(Finding {
                rule: "lists",
                file: path.to_string_lossy().into_owned(),
                line: 1,
                what: "it is neither recorded list, so no row of it would be read".to_owned(),
                fix: format!(
                    "Take it out of `lists/`, which holds {} alone.",
                    List::ALL
                        .map(|list| format!("`{}`", list.file()))
                        .join(" and ")
                ),
            });
        }
    }
    Ok(())
}

/// Reads the cases of one vector file, of the set `set`, into `read`.
fn lines(file: &str, set: usize, text: &str, read: &mut Read) {
    let mut first_at = BTreeMap::new();
    let finding = |line: usize, what: String| Finding {
        rule: "case",
        file: file.to_owned(),
        line,
        what,
        fix:
            "Export the set again: a vector file is written by the export alone, and never by hand."
                .to_owned(),
    };
    // A line ends at `\n` alone, so that a `\r` before it is a character of the line, which no case holds.
    let each = || text.split_terminator('\n');
    if !text.is_empty() && !text.ends_with('\n') {
        read.findings.push(finding(
            each().count(),
            "the file's last line has no end".to_owned(),
        ));
    }
    for (index, line) in each().enumerate() {
        let at = index + 1;
        match case::read(line) {
            Ok(case) if case.company => read.findings.push(Finding {
                rule: "case",
                file: file.to_owned(),
                line: at,
                what: "a case that may never leave the repository it was recorded in stands in this one".to_owned(),
                fix: "Take the line out; it is replayed where it was recorded.".to_owned(),
            }),
            Ok(case) if case.set != set => read.findings.push(finding(
                at,
                format!(
                    "the case `{}` is of set {}, and the file holds set {set}",
                    case.id, case.set
                ),
            )),
            Ok(case) => {
                if let Some(first) = first_at.get(&case.id) {
                    let twice = format!("the case `{}` stands on line {first} too", case.id);
                    read.findings.push(finding(at, twice));
                } else {
                    first_at.insert(case.id.clone(), at);
                    read.cases.push(Recorded {
                        case,
                        file: file.to_owned(),
                        line: at,
                    });
                }
            }
            Err(case::NotACase(what)) => read
                .findings
                .push(finding(at, format!("the line is no case: {what}"))),
        }
    }
}
