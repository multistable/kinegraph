// SPDX-License-Identifier: Apache-2.0
//! The project file, `kinegraph.toml` in the project's folder, read strictly into what starts the project's workers (project §2).
//!
//! The file holds `project`, the version of its format, which is `1`, and `workers`, a list of tables, each of which holds `command`, a list of at least one text. It is refused, in project §2's order: as `no_file` where the folder is not there, with the folder's path, and where it holds no project file, with the path at which the file would stand; as `read_refused` or `file_unreadable`, as the runtime reads a file of TOML; and as `project_refused` where the file is TOML and is not what project §2 states.
//!
//! `project_refused` holds the one violation that describes the file as a value (types §2.5): the first, as the file is written, of a key that project §2 does not state, a value of another form, a `project` that is not `1`, and a table that lacks a key that it needs, the key, told where that table ends: a worker that lacks `command` at the end of its worker, before any violation written after it, and the file that lacks `project` after every other violation of the file; its `expected` is in the validator's words, and its `found` is the kind of value that a JSON reading of the file holds there, a date or a time of TOML being a text, as the reader of the settings file takes one for no text that it reads. The pages give no other order of violations, so the file's own is the one. Each path is as the system resolves it, carried as a line carries a path; a key of the file in the violation's place is a text that the caller gave, carried so too, as its first 128 characters followed by `…` where it is longer (command line §10 item 3).

use std::path::{Path, PathBuf};

use cli_runtime::{NotText, cut, cut_path, file_toml, same_file};
use found::Found;
use output::{NoFile, ProgramRefusal, ProjectRefused};
use pointer::Pointer;
use runs::Violation;
use toml::{Table, Value};

/// The name of the project file in the project's folder (project §1).
pub const PROJECT_FILE: &str = "kinegraph.toml";

/// The version of the project file's format that this build reads (project §2).
const VERSION: i64 = 1;

/// A project, as its project file states it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// The project's folder, as the system resolves it.
    pub folder: PathBuf,
    /// The workers, in the order of the file's list: none where the project has no kind of its own.
    pub workers: Vec<Worker>,
}

/// A worker of a project: what starts its program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worker {
    /// The first word of `command`, by which the system finds the program.
    pub program: String,
    /// The words of `command` after the first, which reach the program as its arguments.
    pub arguments: Vec<String>,
}

impl Worker {
    /// Returns the words of `command`, as the file writes them: the program, then its arguments.
    #[must_use]
    pub fn command(&self) -> Vec<String> {
        [
            std::slice::from_ref(&self.program),
            self.arguments.as_slice(),
        ]
        .concat()
    }
}

/// Returns the project whose folder is `folder`, as its project file states it.
///
/// # Errors
///
/// `no_file` of the folder where it is not there, and of the project file where the folder holds none; `read_refused` or `file_unreadable` where the file cannot be read, is not text or is not TOML; `project_refused`, with its violation, where it is TOML and is not what project §2 states.
pub fn project(folder: &Path) -> Result<Project, ProgramRefusal> {
    if !folder.exists() {
        return Err(ProgramRefusal::NoFile(NoFile {
            path: cut_path(folder),
        }));
    }
    let folder = same_file(folder);
    let file = folder.join(PROJECT_FILE);
    let table = file_toml(&file).map_err(NotText::refusal)?;
    let workers = workers(table).map_err(|violation| {
        ProgramRefusal::ProjectRefused(Box::new(ProjectRefused {
            path: cut_path(&file),
            violation,
        }))
    })?;
    Ok(Project { folder, workers })
}

/// Returns the workers that `table`, the project file, states, or the first violation of it.
fn workers(table: Table) -> Result<Vec<Worker>, Violation> {
    let root = Pointer::root();
    let (mut version, mut workers) = (false, Vec::new());
    for (key, value) in table {
        let at = root.key(&cut(&key));
        match key.as_str() {
            "project" => {
                if value.as_integer() != Some(VERSION) {
                    return Err(violation(at, "the value 1", found(&value)));
                }
                version = true;
            }
            "workers" => workers = listed(&at, value)?,
            _ => return Err(violation(at, "no key of this name", found(&value))),
        }
    }
    if !version {
        return Err(required(&root, "project"));
    }
    Ok(workers)
}

/// Returns the workers that `value`, the file's `workers` at `at`, lists, or the first violation of it.
fn listed(at: &Pointer, value: Value) -> Result<Vec<Worker>, Violation> {
    let Value::Array(items) = value else {
        return Err(violation(at.clone(), "a list", found(&value)));
    };
    let mut workers = Vec::new();
    for (index, item) in items.into_iter().enumerate() {
        let at = at.index(index);
        let Value::Table(table) = item else {
            return Err(violation(at, "an object", found(&item)));
        };
        workers.push(worker(&at, table)?);
    }
    Ok(workers)
}

/// Returns the worker that `table`, an item of `workers` at `at`, states, or the first violation of it.
fn worker(at: &Pointer, table: Table) -> Result<Worker, Violation> {
    let mut command = None;
    for (key, value) in table {
        let at = at.key(&cut(&key));
        if key != "command" {
            return Err(violation(at, "no key of this name", found(&value)));
        }
        command = Some(words(&at, value)?);
    }
    let words = command.ok_or_else(|| required(at, "command"))?;
    let mut words = words.into_iter();
    match words.next() {
        Some(program) => Ok(Worker {
            program,
            arguments: words.collect(),
        }),
        None => Err(violation(
            at.key("command"),
            "a list of at least 1 item",
            Found::Array,
        )),
    }
}

/// Returns the words that `value`, a worker's `command` at `at`, lists, or the first violation of it.
fn words(at: &Pointer, value: Value) -> Result<Vec<String>, Violation> {
    let Value::Array(items) = value else {
        return Err(violation(at.clone(), "a list", found(&value)));
    };
    (items.into_iter().enumerate())
        .map(|(index, item)| match item {
            Value::String(word) => Ok(word),
            Value::Integer(_)
            | Value::Float(_)
            | Value::Boolean(_)
            | Value::Datetime(_)
            | Value::Array(_)
            | Value::Table(_) => Err(violation(at.index(index), "text", found(&item))),
        })
        .collect()
}

/// Returns the violation of a table at `at` that lacks `key`, which it needs.
fn required(at: &Pointer, key: &str) -> Violation {
    violation(at.key(key), "this key, which is required", Found::Missing)
}

/// Returns the violation at `at`, where `expected` was expected and `found` found.
fn violation(at: Pointer, expected: &str, found: Found) -> Violation {
    Violation {
        at,
        expected: expected.to_owned(),
        found,
    }
}

/// Returns the kind of value that a JSON reading of the file holds for `value`: a date or a time of TOML is a text.
const fn found(value: &Value) -> Found {
    match value {
        Value::String(_) | Value::Datetime(_) => Found::String,
        Value::Integer(_) | Value::Float(_) => Found::Number,
        Value::Boolean(_) => Found::Boolean,
        Value::Array(_) => Found::Array,
        Value::Table(_) => Found::Object,
    }
}
