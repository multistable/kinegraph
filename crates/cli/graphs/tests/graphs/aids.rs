// SPDX-License-Identifier: Apache-2.0
//! What the tests of `check` share: a folder of each test's own, the files written into it, the texts of a document and of a lock file, and the leaf run over paths as the program runs it.

use std::fs;
use std::path::{Path, PathBuf};

use kinegraph_cli_graphs::Leaf;
use output::{Checked, ProgramRefusal};
use serde_json::{Map, Value};

/// A lock file that holds the manifest of `shop.refund@1`, an effect.
pub(crate) const LOCK: &str = r#"{"lock":1,"kinds":[{"manifest":1,"kind":"shop.refund","version":"1","shape":"effect","description":"Refund an order.","config":{"type":"object","properties":{"order_id":{"type":"string"}},"required":["order_id"],"additionalProperties":false},"ports":{"main":{"schema":{"type":"object","properties":{"refund_id":{"type":"string"}},"required":["refund_id"]}}},"failures":{"shop.busy":{"description":"The desk is closed."}}}]}"#;

/// Returns a folder of a test's own, `name`, the initials of the test's name, so that the paths that the leaf gives stay short enough to be carried whole; under cargo's own temporary folder, empty.
pub(crate) fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(env!("CARGO_PKG_NAME"))
        .join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// Writes `bytes` at `name` under `folder`, making the folders on the way, and returns its path.
pub(crate) fn written(folder: &Path, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
    let path = folder.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, bytes).unwrap();
    path
}

/// Returns a document of the workflow `name` that the check refuses nothing in, and that names no kind beyond kinegraph's own: a start, then a wait.
pub(crate) fn plain(name: &str) -> String {
    format!(
        r#"{{"kinegraph":1,"name":"{name}","nodes":[{{"id":"start","kind":"on_start@1"}},{{"id":"pause","kind":"wait@1","with":{{"duration_seconds":60}}}}],"edges":[{{"from":"start","to":"pause"}}]}}"#
    )
}

/// Returns a document of the workflow `name` that names `shop.refund@1`, which the check takes beside [`LOCK`] alone.
pub(crate) fn refunding(name: &str) -> String {
    format!(
        r#"{{"kinegraph":1,"name":"{name}","nodes":[{{"id":"start","kind":"on_start@1"}},{{"id":"refund","kind":"shop.refund@1","with":{{"order_id":"o1"}}}}],"edges":[{{"from":"start","to":"refund"}}]}}"#
    )
}

/// Returns a document of the workflow `name` with one field that it does not take, `colour`, which the check refuses.
pub(crate) fn coloured(name: &str) -> String {
    plain(name).replacen('{', r#"{"colour":"red","#, 1)
}

/// Returns what `check` gives over `paths`, each as a path is given, with `started` as the folder in which the program was started.
pub(crate) fn checked(paths: &[&Path], started: &Path) -> Result<Checked, ProgramRefusal> {
    let mut args = Map::new();
    if !paths.is_empty() {
        let paths = (paths.iter()).map(|path| Value::from(path.to_string_lossy().into_owned()));
        args.insert("path".to_owned(), Value::Array(paths.collect()));
    }
    Leaf::Check.ran(&args, &|| Some(started.to_owned()))
}

/// Returns a path as a refusal or a finding holds it: cut as a line carries a path.
pub(crate) fn at(path: &Path) -> String {
    cli_runtime::cut_path(path)
}

/// Returns the findings of `document_refused`, each as its file and its rule, or panics where `refused` is another refusal.
pub(crate) fn found(refused: &ProgramRefusal) -> (u32, Vec<(String, &'static str)>) {
    let ProgramRefusal::DocumentRefused(refused) = refused else {
        panic!("not document_refused: {refused:?}");
    };
    let findings = (refused.findings.iter()).map(|finding| {
        let file = finding
            .location
            .as_ref()
            .map(|location| location.file.clone());
        (file.unwrap_or_default(), finding.rule.name())
    });
    (refused.count, findings.collect())
}
