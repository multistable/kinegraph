// SPDX-License-Identifier: Apache-2.0
//! When `test` names `kinegraph dev` as its next action (command line §8): where every scenario passed, and it worked on one folder, the one that it was given or, given no path, the one in which the program was started, and that folder holds the project file (project §1); the folder as the system resolves it, as one shell word. A folder that is no project, a file, or two paths give none.

use std::path::Path;

use output::Tested;

use crate::aids::{completing, passed, plain, written};
use crate::shared::folder;

/// Returns the commands of the next actions that `test` gives over `paths`, started in `started`, where every scenario passed, and holds that it rehearsed `count` scenarios.
fn commands(paths: &[&Path], started: &Path, count: u32) -> Vec<String> {
    let passed = passed(paths, started).unwrap();
    assert_eq!(passed.result, Tested { passed: count });
    (passed.next_actions.into_iter())
        .map(|action| action.command)
        .collect()
}

/// Writes into `folder` a document and one scenario of it that passes, and, where `project` is so, the project file.
fn rehearsable(folder: &Path, project: Project) {
    written(folder, "d.workflow.json", plain("d"));
    written(
        folder,
        "a.scenario.json",
        completing("a", "d.workflow.json"),
    );
    match project {
        Project::Is => {
            written(folder, "kinegraph.toml", "project = 1\n");
        }
        Project::IsNot => {}
    }
}

/// Whether a folder holds the project file.
#[derive(Clone, Copy)]
enum Project {
    /// It holds it.
    Is,
    /// It holds none.
    IsNot,
}

/// Returns `kinegraph dev` of `folder`, as the system resolves it, as one shell word.
fn dev(folder: &Path) -> String {
    let resolved = std::fs::canonicalize(folder).unwrap();
    format!(
        "kinegraph dev {}",
        cli_runtime::shell_word(resolved.to_str().unwrap())
    )
}

/// Given one folder that is a project, `test` names `kinegraph dev` of that folder, as the system resolves it, as its next action.
///
/// Scenario: a project `my refunds`, whose name holds a space, holds a document, one scenario of it and the project file; `test` is given `my refunds/..//my refunds`, from the folder above it.
///
/// Expected behavior:
/// - it rehearsed one scenario, which passed;
/// - its one next action is `kinegraph dev` of the project's folder as the system resolves it, with no `..`, in single quotes.
#[test]
fn one_folder_given_that_is_a_project_names_dev_of_it() {
    let started = folder("ofgtiapndoi");
    let project = started.join("my refunds");
    rehearsable(&project, Project::Is);

    let commands = commands(&[Path::new("my refunds/..//my refunds")], &started, 1);

    assert_eq!(commands, [dev(&project)]);
    assert!(commands[0].ends_with("/my refunds'"), "{commands:?}");
}

/// Given no path, started in a project, `test` names `kinegraph dev` of that folder as its next action.
///
/// Scenario: a project holds a document, one scenario of it and the project file; `test` is given no path, started in the project.
///
/// Expected behavior:
/// - it rehearsed one scenario, which passed;
/// - its one next action is `kinegraph dev` of the project's folder as the system resolves it.
#[test]
fn no_path_started_in_a_project_names_dev_of_it() {
    let project = folder("npsiapndoi");
    rehearsable(&project, Project::Is);

    let commands = commands(&[], &project, 1);

    assert_eq!(commands, [dev(&project)]);
}

/// A folder that holds no project file gives no next action, whether it is given or the program was started in it.
///
/// Scenario: a folder holds a document and one scenario of it, and no project file; `test` is given the folder, then no path, started in it.
///
/// Expected behavior:
/// - each rehearsed one scenario, which passed;
/// - neither gives a next action.
#[test]
fn a_folder_that_is_no_project_gives_no_next_action() {
    let plain = folder("aftinpgnna");
    rehearsable(&plain, Project::IsNot);

    let given = commands(&[&plain], &plain, 1);
    let started = commands(&[], &plain, 1);

    assert_eq!((given, started), (Vec::new(), Vec::new()));
}

/// A file gives no next action, though it stands in a project.
///
/// Scenario: a project holds a document, one scenario of it and the project file; `test` is given the scenario's file.
///
/// Expected behavior:
/// - it rehearsed one scenario, which passed;
/// - it gives no next action.
#[test]
fn a_file_gives_no_next_action() {
    let project = folder("afgnna");
    rehearsable(&project, Project::Is);

    let commands = commands(&[&project.join("a.scenario.json")], &project, 1);

    assert_eq!(commands, Vec::<String>::new());
}

/// Two folders give no next action, though each is a project.
///
/// Scenario: two projects each hold a document, one scenario of it and the project file; `test` is given both folders.
///
/// Expected behavior:
/// - it rehearsed two scenarios, each of which passed;
/// - it gives no next action.
#[test]
fn two_folders_give_no_next_action() {
    let started = folder("tfgnna");
    let (one, two) = (started.join("one"), started.join("two"));
    rehearsable(&one, Project::Is);
    rehearsable(&two, Project::Is);

    let commands = commands(&[&one, &two], &started, 2);

    assert_eq!(commands, Vec::<String>::new());
}
