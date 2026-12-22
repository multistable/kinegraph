// SPDX-License-Identifier: Apache-2.0
//! The checks of a lock file: its own fields and its manifests, each by its kind and version;
//! an effect's manifest whole, but for its examples' ports and values; and the schemas in it,
//! as far as their positions and their types are read; then a manifest judged alone, and the
//! lock file of manifests so judged. What they share: the lock file of the page's effect and
//! process, changed in one place, and what the check makes of it.

mod alone;
mod config;
mod effect;
mod file;
pub(crate) mod projects;
mod schemas;

use kinegraph_check::{LockFile, check_lock_file, parse};
use serde_json::{Value, json};

use crate::document::changed;

/// Returns the manifest of the page's effect, `shop.refund@1` (manifest §1).
pub(crate) fn refund() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.refund",
        "version": "1",
        "shape": "effect",
        "description": "Refund an order at the shop's payment desk.",
        "config": {
            "type": "object",
            "properties": {
                "order_id": {"type": "string", "x-takes": "expression"},
                "cents": {"type": "integer", "minimum": 1, "x-takes": "expression"},
                "note": {"type": "string", "x-takes": "template"}
            },
            "required": ["order_id", "cents"],
            "additionalProperties": false
        },
        "ports": {
            "main": {
                "schema": {"type": "object", "properties": {"refund_id": {"type": "string"}}, "required": ["refund_id"]}
            }
        },
        "failures": {
            "shop.busy": {"description": "The payment desk is closed, and opens again."}
        },
        "retry": {"attempts": 3},
        "examples": [
            {"with": {"order_id": "o1", "cents": 500}, "port": "main", "output": {"refund_id": "r1"}}
        ]
    })
}

/// Returns the manifest of the page's process, `shop.pick@1` (manifest §3).
pub(crate) fn pick() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.pick",
        "version": "1",
        "shape": "process",
        "description": "Wait for a packer to pick an order, for three days at most.",
        "config": {
            "type": "object",
            "properties": {"order_id": {"type": "string", "x-takes": "expression"}},
            "required": ["order_id"],
            "additionalProperties": false
        },
        "ports": {
            "picked": {"closes": true, "schema": {"type": "object"}},
            "expired": {"closes": true, "schema": {"type": "object"}}
        },
        "state": {"type": "object"}
    })
}

/// Returns a lock file of the page's effect and then its process.
pub(crate) fn lock_file() -> Value {
    json!({"lock": 1, "kinds": [refund(), pick()]})
}

/// Returns the lock file that the check makes of `lock_file`, written out and parsed, or its
/// findings, each as its `at` and its message.
pub(crate) fn checked(lock_file: &Value) -> Result<LockFile, Vec<(String, String)>> {
    let parsed = parse(&lock_file.to_string(), None).unwrap();
    check_lock_file(&parsed).map_err(|findings| {
        findings
            .into_iter()
            .map(|finding| (finding.at.to_string(), finding.message))
            .collect()
    })
}

/// Returns the findings that refuse `lock_file`.
pub(crate) fn refused(lock_file: &Value) -> Vec<(String, String)> {
    checked(lock_file).unwrap_err()
}

/// Returns the findings that refuse the [`lock_file`] with `value` at `at`, or with nothing
/// there where `value` is none.
pub(crate) fn refused_with(at: &str, value: Option<Value>) -> Vec<(String, String)> {
    refused(&changed(lock_file(), at, value))
}

/// Returns whether the check takes the [`lock_file`] with `value` at `at`, or with nothing
/// there where `value` is none.
pub(crate) fn taken_with(at: &str, value: Option<Value>) -> bool {
    checked(&changed(lock_file(), at, value)).is_ok()
}
