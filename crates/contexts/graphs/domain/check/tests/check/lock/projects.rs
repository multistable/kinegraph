// SPDX-License-Identifier: Apache-2.0
//! What a test makes of a project of effects: the manifest of an effect, the lock file of
//! manifests, and a document's graph checked beside them. It names the check's crate `check`,
//! as every crate's tests that hold it do.

use serde_json::{Value, json};

/// Returns the manifest of the effect `kind` at `version`, of no configuration, described by
/// `description`.
pub(crate) fn effect(kind: &str, version: &str, description: &str) -> Value {
    json!({
        "manifest": 1,
        "kind": kind,
        "version": version,
        "shape": "effect",
        "description": description,
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}}
    })
}

/// Returns the lock file that the check makes of `manifests`.
pub(crate) fn lock_file(manifests: &[Value]) -> check::LockFile {
    let text = json!({"lock": 1, "kinds": manifests}).to_string();
    check::check_lock_file(&check::parse(&text, None).unwrap()).unwrap()
}

/// Returns the graph that the check makes of `text`, a document's file, beside the lock file of
/// `manifests`.
pub(crate) fn checked_beside(text: &str, manifests: &[Value]) -> check::Graph {
    check::check(&check::parse(text, None).unwrap(), &lock_file(manifests)).unwrap()
}
