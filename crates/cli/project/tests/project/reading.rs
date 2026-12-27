// SPDX-License-Identifier: Apache-2.0
//! The project file, read strictly into its workers, or refused in project §2's order.

use std::fs;
use std::path::Path;

use kinegraph_cli_project::{PROJECT_FILE, Project, Worker, project};
use output::{FileUnreadable, NoFile, ProgramRefusal};
use serde_json::{Value, json};

use crate::shared::folder;

/// Returns the folder of the test `name`'s own, holding a project file that writes `text`.
fn written(name: &str, text: &str) -> std::path::PathBuf {
    let folder = folder(name);
    fs::write(folder.join(PROJECT_FILE), text).unwrap();
    folder
}

/// Returns the violation, as JSON, of the project file that `text` writes, in the folder of the test `name`'s own, or none where the file is not refused as `project_refused`.
fn violation(name: &str, text: &str) -> Option<Value> {
    let folder = written(name, text);
    match project(&folder) {
        Err(ProgramRefusal::ProjectRefused(refused)) => {
            assert_eq!(refused.path, at(&folder.join(PROJECT_FILE)));
            Some(serde_json::to_value(&refused.violation).unwrap())
        }
        Ok(_) | Err(_) => None,
    }
}

/// Returns `path` as the system resolves it, as a refusal holds it.
fn at(path: &Path) -> String {
    fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// A project file is read into its workers, in the order of its list, each with the words of its `command`.
///
/// Scenario: a project file writes `project = 1` and two workers, the first by `uv` with four arguments and the second by `./worker` alone; then one writes `project = 1` alone.
///
/// Expected behavior:
/// - the first is the project of its folder as the system resolves it, with the two workers in order, each with its program and its arguments, and `command` gives back each one's words;
/// - the second has no worker.
#[test]
fn a_project_file_is_read_into_its_workers_in_order() {
    let text = "project = 1\n\n[[workers]]\ncommand = [\"uv\", \"run\", \"python\", \"-m\", \"refunds.worker\"]\n\n[[workers]]\ncommand = [\"./worker\"]\n";
    let folder = written("two", text);
    let alone = written("none", "project = 1\n");

    let read = project(&folder).unwrap();

    let words = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect();
    assert_eq!(
        read,
        Project {
            folder: fs::canonicalize(&folder).unwrap(),
            workers: vec![
                Worker {
                    program: "uv".to_owned(),
                    arguments: words(&["run", "python", "-m", "refunds.worker"]),
                },
                Worker {
                    program: "./worker".to_owned(),
                    arguments: Vec::new(),
                },
            ],
        }
    );
    let command: Vec<String> = words(&["uv", "run", "python", "-m", "refunds.worker"]);
    assert_eq!(read.workers[0].command(), command);
    assert_eq!(project(&alone).unwrap().workers, Vec::new());
}

/// A folder that is not there, or holds no project file, is `no_file`; a project file that is not read as TOML is `file_unreadable`.
///
/// Scenario: `project` is given a folder that is not there; one that holds no project file; one whose project file is no TOML, `project = `; and one in which `kinegraph.toml` is a folder.
///
/// Expected behavior:
/// - the first is `no_file` with the folder's path;
/// - the second is `no_file` with the path at which the file would stand, as the system resolves its folder;
/// - the third is `file_unreadable` of `not_toml`, with its path;
/// - the fourth is `file_unreadable` of `folder`, with its path.
#[test]
fn a_project_file_that_is_not_there_or_not_toml_is_refused_as_a_file() {
    let gone = folder("gone").join("nowhere");
    let empty = folder("empty");
    let broken = written("broken", "project = ");
    let named = folder("named");
    fs::create_dir(named.join(PROJECT_FILE)).unwrap();

    assert_eq!(
        project(&gone),
        Err(ProgramRefusal::NoFile(NoFile {
            path: gone.to_string_lossy().into_owned(),
        }))
    );
    assert_eq!(
        project(&empty),
        Err(ProgramRefusal::NoFile(NoFile {
            path: format!("{}/{PROJECT_FILE}", at(&empty)),
        }))
    );
    let Err(ProgramRefusal::FileUnreadable(FileUnreadable::NotToml {
        path,
        line: _,
        column: _,
    })) = project(&broken)
    else {
        panic!("{:?}", project(&broken));
    };
    assert_eq!(path, at(&broken.join(PROJECT_FILE)));
    assert_eq!(
        project(&named),
        Err(ProgramRefusal::FileUnreadable(FileUnreadable::Folder {
            path: at(&named.join(PROJECT_FILE)),
        }))
    );
}

/// A project file that is TOML and not what project §2 states is `project_refused`, with the one violation that describes it, the first as the file is written, in the validator's words.
///
/// Scenario: project files with a key that §2 does not state, a `project` of 2, of `"1"` and of 1.0, no `project`, `workers` as a text, a worker that is a number, a worker with no `command`, an empty `command`, a `command` with a number, a worker with a key beside `command`, a `command` that holds a date of TOML, one with a bad `project` written after a bad worker, one with a bad `project` written after a worker with no `command`, and one with a worker with no `command` before a worker whose `command` is a number.
///
/// Expected behavior:
/// - each is refused with its project file's path and the violation at the place written, with its `expected` and `found`;
/// - a `project` missing is said at `/project`, after every other key is read, and found `missing`;
/// - a date of TOML is found a `string`;
/// - of two faults, the one written first is the violation;
/// - a worker that lacks `command` is said where that worker ends, before a fault written after it.
#[test]
fn a_project_file_that_is_not_what_section_2_states_is_refused_with_its_violation() {
    let cases = [
        (
            "project = 1\nname = \"refunds\"\n",
            "/name",
            "no key of this name",
            "string",
        ),
        ("project = 2\n", "/project", "the value 1", "number"),
        ("project = \"1\"\n", "/project", "the value 1", "string"),
        ("project = 1.0\n", "/project", "the value 1", "number"),
        (
            "workers = []\n",
            "/project",
            "this key, which is required",
            "missing",
        ),
        (
            "project = 1\nworkers = \"uv\"\n",
            "/workers",
            "a list",
            "string",
        ),
        (
            "project = 1\nworkers = [1]\n",
            "/workers/0",
            "an object",
            "number",
        ),
        (
            "project = 1\n[[workers]]\n",
            "/workers/0/command",
            "this key, which is required",
            "missing",
        ),
        (
            "project = 1\n[[workers]]\ncommand = []\n",
            "/workers/0/command",
            "a list of at least 1 item",
            "array",
        ),
        (
            "project = 1\n[[workers]]\ncommand = [\"uv\", 1]\n",
            "/workers/0/command/1",
            "text",
            "number",
        ),
        (
            "project = 1\n[[workers]]\ncommand = [\"uv\"]\ncmd = [\"uv\"]\n",
            "/workers/0/cmd",
            "no key of this name",
            "array",
        ),
        (
            "project = 1\n[[workers]]\ncommand = [1979-05-27]\n",
            "/workers/0/command/0",
            "text",
            "string",
        ),
        (
            "workers = [1]\nproject = 2\n",
            "/workers/0",
            "an object",
            "number",
        ),
        (
            "workers = [{}]\nproject = 2\n",
            "/workers/0/command",
            "this key, which is required",
            "missing",
        ),
        (
            "project = 1\nworkers = [{}, {command = 1}]\n",
            "/workers/0/command",
            "this key, which is required",
            "missing",
        ),
    ];

    for (text, at, expected, found) in cases {
        assert_eq!(
            violation("violation", text),
            Some(json!({"at": at, "expected": expected, "found": found})),
            "{text}"
        );
    }
}

/// A key of the project file in a violation's place is carried as a line carries a text that the caller gave: its first 128 characters, followed by `…`.
///
/// Scenario: a project file writes a key of 5,000 characters beside `project = 1`; then one whose worker writes such a key beside its `command`.
///
/// Expected behavior:
/// - each is refused as `project_refused`, with the violation at the key's first 128 characters followed by `…`, under the root and under the worker.
#[test]
fn a_long_key_is_carried_cut() {
    let key = "k".repeat(5_000);
    let kept = format!("{}…", "k".repeat(128));

    let top = violation("longtop", &format!("project = 1\n{key} = 1\n"));
    let worker = violation(
        "longworker",
        &format!("project = 1\n[[workers]]\ncommand = [\"uv\"]\n{key} = 1\n"),
    );

    let at = |found: Option<Value>| found.map(|found| found["at"].clone());
    assert_eq!(at(top), Some(json!(format!("/{kept}"))));
    assert_eq!(at(worker), Some(json!(format!("/workers/0/{kept}"))));
}
