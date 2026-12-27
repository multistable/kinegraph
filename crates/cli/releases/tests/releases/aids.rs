// SPDX-License-Identifier: Apache-2.0
//! What the tests of the leaves of releases share: the texts of documents, of a lock file and of scenarios, written into a folder of each test's own, and the line that the program makes of a leaf run with its words, from that folder, against a server of the test's own about the space `shop`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use cli_client::{Asking, Files, Variables};
use kinegraph_cli_releases::Leaf;
use serde_json::{Value, json};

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

/// Returns a scenario named `name` of the document at `document` that expects its run's status to be `status`.
pub(crate) fn expecting(name: &str, document: &str, status: &str) -> String {
    json!({"scenario": 1, "name": name, "document": document, "expect": {"status": status}})
        .to_string()
}

/// Returns a scenario named `name` of a [`refunding`] document at `document`, whose refund gives `r1`, and which expects its run to complete.
pub(crate) fn refunded(name: &str, document: &str) -> String {
    json!({
        "scenario": 1,
        "name": name,
        "document": document,
        "stand_ins": {"refund": {"output": {"refund_id": "r1"}}},
        "expect": {"status": "completed"},
    })
    .to_string()
}

/// Returns `text`, a document or a manifest, as the JSON object that it writes.
pub(crate) fn object(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// Returns the line, as JSON, that the program makes of `leaf` run with `words`, from the folder `started`, against the server at `server` about the space `shop`, with no variable and no standard input.
pub(crate) fn line_of(leaf: Leaf, words: &Value, started: &Path, server: &str) -> Value {
    let mut args = words.as_object().unwrap().clone();
    args.insert("server".to_owned(), json!(server));
    args.insert("space".to_owned(), json!("shop"));
    let variables = HashMap::new();
    let started = started.to_owned();
    let asking = Asking {
        judged: Variables::judged(&variables, |member| args.contains_key(member)).unwrap(),
        variables: &variables,
        files: Files {
            folder: &move || Some(started.clone()),
            input: None,
        },
    };
    let description = leaf.description().unwrap();
    let line = cli_client::line(&leaf, &description, &args, asking).unwrap();
    serde_json::from_str(&line.text().unwrap()).unwrap()
}

/// Returns the commands of the next actions of `line`.
pub(crate) fn commands(line: &Value) -> Vec<String> {
    (line["next_actions"].as_array().unwrap().iter())
        .map(|action| action["command"].as_str().unwrap().to_owned())
        .collect()
}
