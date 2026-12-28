// SPDX-License-Identifier: Apache-2.0
//! What the tests of `test` share: the files written into a folder of each test's own, whose name is the initials of the test's name so that the paths that the leaf gives stay short, the texts of documents, of a lock file and of scenarios, and the leaf run over paths as the program runs it, with its next actions or without.

use std::fs;
use std::path::{Path, PathBuf};

use kinegraph_cli_rehearsals::{Leaf, NotTested, Passed};
use output::{ProgramRefusal, Tested};
use serde_json::{Map, Value, json};

/// A lock file that holds the manifest of `shop.refund@1`, an effect, with no example.
pub(crate) const LOCK: &str = r#"{"lock":1,"kinds":[{"manifest":1,"kind":"shop.refund","version":"1","shape":"effect","description":"Refund an order.","config":{"type":"object","properties":{"order_id":{"type":"string"}},"required":["order_id"],"additionalProperties":false},"ports":{"main":{"schema":{"type":"object","properties":{"refund_id":{"type":"string"}},"required":["refund_id"]}}},"failures":{"shop.busy":{"description":"The desk is closed."}}}]}"#;

/// Writes `bytes` at `name` under `folder`, making the folders on the way, and returns its path.
pub(crate) fn written(folder: &Path, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
    let path = folder.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    path
}

/// Returns a document of the workflow `name` that names no kind beyond kinegraph's own: a start, then a wait of a minute, after which its run completes.
pub(crate) fn plain(name: &str) -> String {
    format!(
        r#"{{"kinegraph":1,"name":"{name}","nodes":[{{"id":"start","kind":"on_start@1"}},{{"id":"pause","kind":"wait@1","with":{{"duration_seconds":60}}}}],"edges":[{{"from":"start","to":"pause"}}]}}"#
    )
}

/// Returns a document of the workflow `name` that names `shop.refund@1`, which the check takes beside [`LOCK`] alone: a start, then a refund.
pub(crate) fn refunding(name: &str) -> String {
    format!(
        r#"{{"kinegraph":1,"name":"{name}","nodes":[{{"id":"start","kind":"on_start@1"}},{{"id":"refund","kind":"shop.refund@1","with":{{"order_id":"o1"}}}}],"edges":[{{"from":"start","to":"refund"}}]}}"#
    )
}

/// Returns a scenario named `name` of the document at `document`, from the scenario's folder, that expects its run's status to be `status`.
pub(crate) fn expecting(name: &str, document: &str, status: &str) -> String {
    json!({"scenario": 1, "name": name, "document": document, "expect": {"status": status}})
        .to_string()
}

/// Returns a scenario named `name` of the document at `document` that expects its run to complete, which a run of [`plain`] does.
pub(crate) fn completing(name: &str, document: &str) -> String {
    expecting(name, document, "completed")
}

/// Returns a scenario named `name` of a [`refunding`] document at `document`, whose refund gives `r1`, and which expects that token.
pub(crate) fn refunded(name: &str, document: &str) -> String {
    json!({
        "scenario": 1,
        "name": name,
        "document": document,
        "stand_ins": {"refund": {"output": {"refund_id": "r1"}}},
        "expect": {"status": "completed", "tokens": [{"node": "refund", "port": "main", "holds": {"/refund_id": "r1"}}]},
    })
    .to_string()
}

/// Returns the result that `test` gives over `paths`, each as a path is given, with `started` as the folder in which the program was started.
pub(crate) fn tested(paths: &[&Path], started: &Path) -> Result<Tested, NotTested> {
    passed(paths, started).map(|passed| passed.result)
}

/// Returns what `test` gives over `paths`, each as a path is given, with `started` as the folder in which the program was started: its result with its next actions.
pub(crate) fn passed(paths: &[&Path], started: &Path) -> Result<Passed, NotTested> {
    let mut args = Map::new();
    if !paths.is_empty() {
        let paths = (paths.iter()).map(|path| Value::from(path.to_string_lossy().into_owned()));
        args.insert("path".to_owned(), Value::Array(paths.collect()));
    }
    Leaf::Test.ran(&args, &|| Some(started.to_owned()))
}

/// Returns the refusal that `ran` is, or panics where it is a result or what no reason names.
pub(crate) fn refusal(ran: Result<Tested, NotTested>) -> ProgramRefusal {
    match ran {
        Err(NotTested::Refused(refusal)) => refusal,
        other => panic!("not a refusal: {other:?}"),
    }
}

/// Returns a path as a refusal holds a file: the path as the system resolves it, cut as a line carries a path.
pub(crate) fn file(path: &Path) -> String {
    cli_runtime::cut_path(&cli_runtime::same_file(path))
}

/// Returns a path as a refusal of what was not read holds it: cut as a line carries a path.
pub(crate) fn at(path: &Path) -> String {
    cli_runtime::cut_path(path)
}
