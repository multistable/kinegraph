// SPDX-License-Identifier: Apache-2.0
//! Tests of the program over the histories of `histories/`: what Temporal's library gives a program that is carried on from its history, with no server. `histories/README.md` says what each holds.

#[path = "../../../../../releases/ports/kept-deployments/tests/kept-deployments/keeping.rs"]
#[expect(
    dead_code,
    reason = "these tests keep a deployment with none of its faults"
)]
mod keeping_deployments;

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::Arc;

use access::Space;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use serde_json::Value;
use starting::CheckedGraphs;
use temporalio_client::WorkflowHistory;
use temporalio_sdk::workflow_replayer::{
    WorkflowReplayError, WorkflowReplayFailure, WorkflowReplayer, WorkflowReplayerOptions,
};
use tokio::sync::mpsc::unbounded_channel;

use self::keeping_deployments::Keeping;
use super::Program;
use crate::Queues;

/// The folder of the kept histories.
const HISTORIES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/histories");

/// The page of the folder, which lists each history that is kept.
const PAGE: &str = "README.md";

/// Returns the text of the file `file` of `histories/`.
fn text_of(file: &str) -> String {
    std::fs::read_to_string(Path::new(HISTORIES).join(file)).expect(file)
}

/// Carries the program through the whole of the history that `kept`, what the file `file` holds, gives, by Temporal's library, as where a worker takes a program up from its history, over a map that holds the graph of its revision.
///
/// # Errors
///
/// Why the library does not go on, as where what the program asks for is not what the history holds.
fn gone_on_from(file: &str, kept: &Value) -> Result<(), WorkflowReplayError> {
    let text = |of: &str| kept[of].as_str().expect(file).to_owned();
    let document: Value = serde_json::from_str(&text("document")).expect(file);
    let workflow = WorkflowName::written(document["name"].as_str().expect(file)).expect(file);
    let revision: Digest = text("revision").parse().expect(file);
    let manifests = kept["manifests"].as_array().expect(file).iter();
    let space: Space = "shop".parse().unwrap();
    let deployed = Keeping::default();
    let of_the_run = Kept {
        workflow: workflow.clone(),
        digest: revision.clone(),
        document: text("document"),
        manifests: (manifests.map(|manifest| manifest.as_str().expect(file).to_owned())).collect(),
    };
    deployed.deploy(&space, &[of_the_run]);
    let history = WorkflowHistory::from_json(kept["history"].to_string().as_bytes()).expect(file);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let graphs = Arc::new(CheckedGraphs::new(NonZeroUsize::MIN));
        let held = graphs.graph(&deployed, &space, &workflow, &revision).await;
        held.expect(file);
        let (loads, _asked) = unbounded_channel();
        let queues = Queues::new("kinegraph".to_owned(), BTreeMap::new());
        let options = WorkflowReplayerOptions::new()
            .register_workflow_with_factory(move || {
                Program::new(Arc::clone(&graphs), loads.clone(), queues.clone(), None)
            })
            .unwrap()
            .build();
        let replayer = WorkflowReplayer::new(options)?;
        replayer.replay_workflow(history).await
    })
}

/// A run is carried on from each history that is kept as it was: the program asks Temporal for the same things, in the same tasks, in the same order.
///
/// Scenario: each `.json` file that stands in `histories/`, or that the list of its `README.md` names, is read, and the program is carried through the whole of its history.
///
/// Expected behavior:
/// - the list names at least one history;
/// - each file that the list names stands in the folder, and the list names each that does;
/// - of each, the library finds that what the program asks for is what the history holds, from its first task to its end.
///
/// It names each file of which one of these is not so, and then the part of `README.md` that says what to do. It breaks where the program asks for anything more, such as a timer, and where a step's commands, its record's write or the answer to its message come in another place, or the end of a timer is taken before the signal of its task.
#[test]
fn every_kept_history_is_gone_on_from() {
    let listed: BTreeSet<String> = (text_of(PAGE).lines())
        .filter_map(|line| line.strip_prefix("- `")?.split_once(".json`"))
        .map(|(name, _)| format!("{name}.json"))
        .collect();
    let standing: BTreeSet<String> = (std::fs::read_dir(HISTORIES).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .map(|path| path.file_name().unwrap().to_str().unwrap().to_owned())
        .collect();
    let mut stranded = Vec::new();
    for file in listed.union(&standing) {
        if !standing.contains(file) {
            stranded.push(format!("{file}: {PAGE} lists it, and it is not there"));
            continue;
        }
        if !listed.contains(file) {
            stranded.push(format!("{file}: {PAGE} does not list it"));
        }
        let kept: Value = serde_json::from_str(&text_of(file)).expect(file);
        if let Err(why) = gone_on_from(file, &kept) {
            stranded.push(format!("{file}: {why}"));
        }
    }
    assert!(!listed.is_empty(), "{PAGE} lists no history");
    assert!(
        stranded.is_empty(),
        "{}\nWhat to do: `histories/{PAGE}`, \"When one turns red\"",
        stranded.join("\n")
    );
}

/// Turns about, in `kept`, the two commands of its history that ask for an activity of the type `of`: what each asks for stands at the other's place, and each event that names one of the two by its place names the other.
fn turned_about(kept: &mut Value, of: &str) {
    const ASKED: &str = "ActivityTaskScheduledEventAttributes";
    let events = kept["history"]["events"].as_array_mut().unwrap();
    let asked: Vec<usize> = (events.iter().enumerate())
        .filter(|(_, event)| event["attributes"][ASKED]["activity_type"]["name"] == of)
        .map(|(at, _)| at)
        .collect();
    let [one, other] = asked[..] else {
        panic!("not two activities of the type {of}: {asked:?}");
    };
    let places = [one, other].map(|at| events[at]["event_id"].clone());
    let first = events[one]["attributes"].take();
    let second = std::mem::replace(&mut events[other]["attributes"], first);
    events[one]["attributes"] = second;
    for event in events {
        for attributes in event["attributes"].as_object_mut().unwrap().values_mut() {
            let Some(named) = attributes.get_mut("scheduled_event_id") else {
                continue;
            };
            if let Some(at) = places.iter().position(|place| place == named) {
                *named = places[1 - at].clone();
            }
        }
    }
}

/// A history in which two commands of one step stand the other way round is not gone on from (Temporal runner §4, law E1).
///
/// Scenario: in the history of `two_jobs.json`, whose first step asks for the job `deposit` and then for the job `fee`, the two are turned about, each with the events of its attempt, and the program is carried through it.
///
/// Expected behavior:
/// - the library refuses it, as a history that holds something else than the program asks for.
///
/// It breaks where the program issues a step's commands in the reverse of their order: the history that is turned about is then what it asks for.
#[test]
fn a_history_with_two_commands_turned_about_is_not_gone_on_from() {
    let file = "two_jobs.json";
    let mut kept: Value = serde_json::from_str(&text_of(file)).unwrap();
    turned_about(&mut kept, "shop.charge@1");
    let went = gone_on_from(file, &kept);
    assert!(
        matches!(
            went,
            Err(WorkflowReplayError::Replay(
                WorkflowReplayFailure::Nondeterminism { message: _ }
            ))
        ),
        "{went:?}"
    );
}
