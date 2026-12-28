// SPDX-License-Identifier: Apache-2.0
//! Where `kinegraph dev` keeps its store (project §5): where no setting names its file, `.kinegraph/dev.db` in the project's folder, wherever the program was started; a `store.data` that a setting gives, read from the folder in which the program was started, as every path of the settings is (settings §1); and the store's own writes, which start no pass.
//!
//! The projects are those of `developing.rs`, and `dev` is started from the folder above the project's, as a caller outside the project starts it. A folder that `dev` cannot take refuses it before its settings are judged, so that no default of the start folder's refuses it.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::developing::{DOCUMENT, Developing, END, Workers, project};
use crate::ran::{ran, ran_as_written};
use crate::running::DEVELOPMENT;
use crate::shared::folder;

/// Returns the file of the store that `dev` keeps in `folder` where no setting names one.
fn stored(folder: &Path) -> PathBuf {
    folder.join(".kinegraph").join("dev.db")
}

/// Returns the changes of `deployment`, a deployment as a reply holds it, each as its workflow and what changed of it.
fn changes(deployment: &Value) -> Vec<(String, String)> {
    (deployment["changes"].as_array().unwrap().iter())
        .map(|change| {
            let text = |member: &str| change[member].as_str().unwrap().to_owned();
            (text("workflow"), text("change"))
        })
        .collect()
}

/// `dev`, given a folder and started elsewhere, keeps its store in that folder where no setting names its file.
///
/// Scenario: `dev` is run over `refunds`, with no setting, from the folder above it.
///
/// Expected behavior:
/// - once it is ready, `.kinegraph/dev.db` stands in `refunds`;
/// - the folder that it was started in holds no `.kinegraph`.
#[test]
fn dev_started_elsewhere_keeps_its_store_in_the_project_s_folder() {
    let refunds = project("storing-elsewhere", Workers::Refunds);
    let session = refunds.parent().unwrap().to_owned();

    let (_developing, _ready) = Developing::ready(&refunds);

    assert!(stored(&refunds).is_file());
    assert!(!session.join(".kinegraph").exists());
}

/// Two projects that are started from one folder share no store: what is live in the second's space after its `ready` is its own workflows alone, deployed over an empty space.
///
/// Scenario: one folder holds `refunds` and `returns`, a project whose document is of the workflow `returns`; `dev` is run over `refunds` from that folder, and told to end once it is ready; then over `returns` from the same folder; once it is ready, `releases deployment 1` asks its server for the space `dev`'s first deployment.
///
/// Expected behavior:
/// - the first `dev` ends well, with `end` alone after `ready`;
/// - the second's first event is `ready`;
/// - the first deployment of the second's space is its first pass's: it adds `returns`, and changes nothing else, so that no deployment of `refunds` came before it and none is retired;
/// - each project's folder holds its own `.kinegraph/dev.db`, and the folder that both were started in holds no `.kinegraph`.
#[test]
fn two_projects_started_from_one_folder_share_no_store() {
    let refunds = project("storing-two", Workers::Refunds);
    let session = refunds.parent().unwrap().to_owned();
    let returns = session.join("returns");
    std::fs::create_dir(&returns).unwrap();
    std::fs::copy(
        refunds.join("kinegraph.toml"),
        returns.join("kinegraph.toml"),
    )
    .unwrap();
    std::fs::write(
        returns.join("returns.workflow.json"),
        DOCUMENT.replace("\"refunds\"", "\"returns\""),
    )
    .unwrap();

    let (mut first, _ready) = Developing::ready(&refunds);
    first.signal("TERM");
    let (rest, _errors, exit) = first.ended();
    let second = Developing::start(&session, &[&["returns"][..], &DEVELOPMENT].concat());
    let ready = second.event();
    let url = ready["url"].as_str().unwrap();
    let (read, read_exit) = ran(
        &[
            "releases",
            "deployment",
            "1",
            "--server",
            url,
            "--space",
            "dev",
        ],
        &session,
        &[],
    );

    assert_eq!((rest, exit), (vec![END.to_owned()], Some(0)));
    assert_eq!(ready["event"], "ready", "{ready}");
    assert_eq!(read_exit, Some(0), "{read}");
    assert_eq!(
        changes(&read["result"]),
        [("returns".to_owned(), "added".to_owned())],
        "{read}"
    );
    assert!(stored(&refunds).is_file());
    assert!(stored(&returns).is_file());
    assert!(!session.join(".kinegraph").exists());
}

/// A `store.data` that a setting gives is read from the folder in which the program was started, whatever folder `dev` is given.
///
/// Scenario: `dev` is run over `refunds` from the folder above it, with `KINEGRAPH_STORE_DATA` set to the relative path `kept/dev.db`.
///
/// Expected behavior:
/// - once it is ready, `kept/dev.db` stands in the folder that it was started in;
/// - `refunds` holds no `.kinegraph` and no `kept`.
#[test]
fn a_store_file_that_a_setting_gives_is_read_from_the_folder_dev_was_started_in() {
    let refunds = project("storing-given", Workers::Refunds);
    let session = refunds.parent().unwrap().to_owned();

    let (_developing, _ready) =
        Developing::ready_with(&refunds, &[("KINEGRAPH_STORE_DATA", "kept/dev.db")]);

    assert!(session.join("kept").join("dev.db").is_file());
    assert!(!refunds.join(".kinegraph").exists());
    assert!(!refunds.join("kept").exists());
}

/// The writes of `dev`'s store in the project's folder start no pass, where `dev` was started elsewhere.
///
/// Scenario: `dev` is run over `refunds` from the folder above it; once it is ready, a run of `refunds` is started, by `runs start` of its server in the space `dev`, with an event file outside the project's folder, and waited for by `runs start`'s first next action, `runs wait`; then `dev` is told to end.
///
/// Expected behavior:
/// - the run completes;
/// - after `ready`, `dev` writes `end` alone, and ends well: no `checked`, `deployed` or `refused`.
#[test]
fn the_writes_of_a_store_in_the_project_s_folder_start_no_pass() {
    let refunds = project("storing-writes", Workers::Refunds);
    let session = refunds.parent().unwrap().to_owned();
    let event = session.join("order.json");
    std::fs::write(&event, r#"{"order_id": "o1"}"#).unwrap();

    let (mut developing, ready) = Developing::ready(&refunds);
    let url = ready["url"].as_str().unwrap();
    let (begun, _begun_exit) = ran(
        &[
            "runs",
            "start",
            "refunds",
            "--server",
            url,
            "--space",
            "dev",
            "--event",
            &format!("@{}", event.display()),
        ],
        &session,
        &[],
    );
    let wait = begun["next_actions"][0]["command"].as_str().unwrap();
    let (waited, _waited_exit) = ran_as_written(wait, &session, &[]);
    developing.signal("TERM");
    let (rest, _errors, exit) = developing.ended();

    assert_eq!(
        waited["result"]["run"]["status"],
        json!("completed"),
        "{waited}"
    );
    assert_eq!((rest, exit), (vec![END.to_owned()], Some(0)));
}

/// A folder that `dev` cannot take refuses it before its settings are judged: neither `production` nor a start folder whose default store's file cannot be read is said.
///
/// Scenario: `dev` is run over `nothere`, which is not there, with `--mode production`, from a folder whose `.kinegraph/dev.db` is a folder.
///
/// Expected behavior:
/// - it writes one line, the refusal `no_file` of `kinegraph dev`, with the path of `nothere` under the folder that it was started in, and nothing on standard error, and exits 3;
/// - the folder that it was started in holds what it held.
#[test]
fn a_folder_that_dev_cannot_take_is_refused_before_its_settings_are_judged() {
    let at = std::fs::canonicalize(folder("storing-not-taken")).unwrap();
    std::fs::create_dir_all(stored(&at)).unwrap();
    let held = || {
        let mut held: Vec<PathBuf> = (entries_under(&at).into_iter())
            .map(|path| path.strip_prefix(&at).unwrap().to_owned())
            .collect();
        held.sort();
        held
    };
    let before = held();

    let mut developing = Developing::start(
        &at,
        &[&["nothere", "--mode", "production"][..], &DEVELOPMENT].concat(),
    );
    let (lines, errors, exit) = developing.ended();

    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(
        (
            &line["ok"],
            &line["command"],
            &line["error"]["reason"],
            &line["error"]["details"]["path"]
        ),
        (
            &json!(false),
            &json!("kinegraph dev"),
            &json!("no_file"),
            &json!(at.join("nothere").to_string_lossy())
        ),
        "{line}"
    );
    assert_eq!((lines.len(), errors, exit), (1, Vec::new(), Some(3)));
    assert_eq!(held(), before);
}

/// Returns every file and folder under `folder`, each by its path.
fn entries_under(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut within = vec![folder.to_owned()];
    while let Some(next) = within.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                within.push(path.clone());
            }
            found.push(path);
        }
    }
    found
}
