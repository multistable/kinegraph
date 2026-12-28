// SPDX-License-Identifier: Apache-2.0
//! What `dev` takes of graphs (project §5): its making of a project's lock file, which is `kinds lock`'s but for a program that has not ended in its time, and the workflow of a folder's first document that a run is started of by name alone.

use std::fs;
use std::time::Duration;

use cli_project::{Patience, Worker};
use kinegraph_cli_graphs::{Made, checked_folder, made, patience};
use output::{ManifestsNotGiven, NotGivenWhy, ProgramRefusal};

use crate::aids::{plain, written};
use crate::kinds::{effect, lock, printing, project, written_lock};
use crate::shared::folder;

/// `dev`'s making writes the lock file as `kinds lock` writes it, and gives the project file as it read it, with what the lock file states, which a lock file that states the same in another spacing stands for.
///
/// Scenario: a project's one program gives the lock file of `shop.refund@1`; `dev` makes the lock file of the folder, with the patience of `kinds lock`.
///
/// Expected behavior:
/// - it gives the project file of one worker, whose words are the program's;
/// - the folder's lock file holds the text of `kinds lock`, and what it gives stands in the folder;
/// - it stands in the folder once the lock file is written again in another spacing, and no longer once it is written as one that holds no kind.
#[test]
fn dev_s_making_writes_the_lock_file_and_gives_the_project_with_what_it_states() {
    let folder = fs::canonicalize(folder("devmade")).unwrap();
    let refund = effect("shop.refund", "1", "Refund an order.");
    let printed = printing(
        &folder,
        "out.txt",
        &lock(std::slice::from_ref(&refund)),
        None,
    );
    project(&folder, std::slice::from_ref(&printed));

    let Made { project, lock } = made(&folder, &patience()).unwrap();

    let words: Vec<Vec<String>> = (project.workers.iter()).map(Worker::command).collect();
    let file = folder.join("kinds.lock.json");
    let text = fs::read_to_string(&file).unwrap();
    let stood = lock.stands_in(&folder);
    fs::write(&file, text.replace('\n', "\n    ")).unwrap();
    let spaced = lock.stands_in(&folder);
    fs::write(&file, "{\"lock\": 1, \"kinds\": []}\n").unwrap();
    let emptied = lock.stands_in(&folder);
    assert_eq!(words, [printed]);
    assert_eq!(text, written_lock(&[refund]));
    assert_eq!((stood, spaced, emptied), (true, true, false));
}

/// A program of `dev`'s making that has not ended when the time is up gives no manifests, as `timed_out`, with its words and what it said, where `kinds lock` is refused as `leaf_timed_out`.
///
/// Scenario: a project's one program is `/bin/sh`, which writes `waiting` on standard error and waits 30 seconds; `dev` makes the lock file within a patience of one second.
///
/// Expected behavior:
/// - it is refused as `manifests_not_given`, with the program's words and `--manifests`, `timed_out`, and the line `waiting`, of one;
/// - no lock file is written.
#[test]
fn a_program_of_dev_s_making_past_the_time_gives_no_manifests_as_timed_out() {
    let folder = fs::canonicalize(folder("devlate")).unwrap();
    let waiting = ["/bin/sh", "-c", "echo waiting >&2; exec sleep 30"].map(str::to_owned);
    project(&folder, &[waiting.to_vec()]);

    let refused = made(&folder, &Patience::new(Duration::from_secs(1))).err();

    let mut command = waiting.to_vec();
    command.push("--manifests".to_owned());
    assert_eq!(
        refused,
        Some(ProgramRefusal::ManifestsNotGiven(Box::new(
            ManifestsNotGiven {
                command,
                why: NotGivenWhy::TimedOut,
                said: Some(vec!["waiting".to_owned()]),
                said_count: Some(1),
            }
        )))
    );
    assert!(!folder.join("kinds.lock.json").exists());
}

/// The workflow that `dev`'s `ready` starts a run of is that of the folder's first document, in the order of the files' names, whose workflow has exactly one trigger that takes a start by name; and none where no document's has.
///
/// Scenario: a folder holds `alpha.workflow.json`, whose workflow has two triggers `on_start`, and `bravo.workflow.json` and `charlie.workflow.json`, each of one; a second folder holds `alpha.workflow.json` alone.
///
/// Expected behavior:
/// - of the first folder, the workflow is `bravo`;
/// - of the second, there is none.
#[test]
fn the_workflow_started_by_name_is_the_first_document_s_of_one_such_trigger() {
    let several = folder("devseveral");
    let alone = folder("devalone");
    let twice = r#"{"kinegraph":1,"name":"alpha","nodes":[{"id":"one","kind":"on_start@1"},{"id":"two","kind":"on_start@1"},{"id":"first","kind":"wait@1","with":{"duration_seconds":60}},{"id":"second","kind":"wait@1","with":{"duration_seconds":60}}],"edges":[{"from":"one","to":"first"},{"from":"two","to":"second"}]}"#;
    for folder in [&several, &alone] {
        written(folder, "alpha.workflow.json", twice);
    }
    written(&several, "charlie.workflow.json", plain("charlie"));
    written(&several, "bravo.workflow.json", plain("bravo"));

    let of_several = checked_folder(&fs::canonicalize(&several).unwrap()).unwrap();
    let of_alone = checked_folder(&fs::canonicalize(&alone).unwrap()).unwrap();

    assert_eq!(of_several.started.as_deref(), Some("bravo"));
    assert_eq!(of_alone.started, None);
}
