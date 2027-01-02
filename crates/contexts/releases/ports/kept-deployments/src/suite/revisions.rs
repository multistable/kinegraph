// SPDX-License-Identifier: Apache-2.0
//! The revisions that the suite keeps, each named by its digest (deployments §1) and written as a person may write one.

use check::digest;
use deployments::Kept;
use graphs::{KindAndVersion, Name, WorkflowName};
use releases::Differs;
use serde_json::{Map, Value, json};

/// The revisions that the suite keeps.
pub(super) struct Revisions {
    /// A revision of `orders` that names no kind, written across lines.
    pub(super) orders: Kept,
    /// The same revision of `orders`, written on one line: one document written two ways is one revision (law D3).
    pub(super) orders_again: Kept,
    /// A revision of `re-run`, whose name differs from `refunds` first at a hyphen, with a manifest; its document and the manifest written across lines.
    pub(super) rerun: Kept,
    /// The same revision of `re-run` as the other space keeps it, its document and its manifest each written on one line.
    pub(super) rerun_elsewhere: Kept,
    /// A revision of `refunds` whose document is written with a byte order mark, tabs, carriage returns and characters past ASCII, one past the basic plane, and whose manifest's text is no JSON: what keeps it judges nothing.
    pub(super) refunds: Kept,
    /// A later revision of `orders`, with a manifest.
    pub(super) changed: Kept,
    /// What differs between `orders` and `changed`, in each of the three lists: the node `make`, whose value differs, and `pay`, which `changed` alone has; the field `edges`; and the kind `shop.pay@1`, which `changed` alone names.
    pub(super) differs: Differs,
}

impl Revisions {
    /// Returns the six, with what differs between the two of `orders`, or none where a name of theirs is no workflow's name, or one of what differs is no name of its list.
    pub(super) fn new() -> Option<Self> {
        let orders = revision("orders", &json!(1), &[])?;
        let rerun = revision("re-run", &json!(1), &[pay()])?;
        let refunds = revision("refunds", &json!("é 𝄞"), &[pay()])?;
        Some(Self {
            orders_again: Kept {
                document: document("orders", &json!(1), &[]).to_string(),
                ..orders.clone()
            },
            orders,
            rerun_elsewhere: Kept {
                document: document("re-run", &json!(1), &[pay()]).to_string(),
                manifests: vec![pay().to_string()],
                ..rerun.clone()
            },
            rerun,
            refunds: Kept {
                document: format!(
                    "\u{feff}{}",
                    refunds.document.replace("  ", "\t").replace('\n', "\r\n")
                ),
                manifests: vec![ANY_TEXT.to_owned()],
                ..refunds
            },
            changed: revision("orders", &json!(2), &[pay()])?,
            differs: Differs {
                nodes: vec![Name::written("make")?, Name::written("pay")?],
                fields: vec!["edges".to_owned()],
                kinds: vec![KindAndVersion::written("shop.pay@1")?],
            },
        })
    }
}

/// A manifest's text that no parse takes.
const ANY_TEXT: &str = "{ \"manifest\": 1,\n  not JSON";

/// Returns the manifest of the effect `shop.pay@1`.
fn pay() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.pay",
        "version": "1",
        "shape": "effect",
        "description": "Pay an order.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}}
    })
}

/// Returns the document of the workflow `name` that makes `value`, and that names `shop.pay@1` after it where `manifests` holds one.
fn document(name: &str, value: &Value, manifests: &[Value]) -> Value {
    let mut nodes = vec![
        json!({"id": "start", "kind": "on_start@1"}),
        json!({"id": "make", "kind": "transform@1", "with": {"value": value}}),
    ];
    let mut edges = vec![json!({"from": "start", "to": "make"})];
    if !manifests.is_empty() {
        nodes.push(json!({"id": "pay", "kind": "shop.pay@1"}));
        edges.push(json!({"from": "make", "to": "pay"}));
    }
    json!({"kinegraph": 1, "name": name, "nodes": nodes, "edges": edges})
}

/// Returns the revision of the workflow `name` as it is kept: a document that makes `value`, and where `manifests` holds one, that names `shop.pay@1` after it; each text written across lines; named by its digest (deployments §1). None where `name` is no workflow's name.
fn revision(name: &str, value: &Value, manifests: &[Value]) -> Option<Kept> {
    let document = document(name, value, manifests);
    let mut kinds = Map::new();
    for manifest in manifests {
        kinds.insert(
            "shop.pay@1".to_owned(),
            Value::String(digest(manifest).as_str().to_owned()),
        );
    }
    let named = json!({"document": digest(&document).as_str(), "kinds": kinds});
    Some(Kept {
        workflow: WorkflowName::written(name)?,
        digest: digest(&named),
        document: format!("{document:#}\n"),
        manifests: manifests
            .iter()
            .map(|manifest| format!("{manifest:#}\n"))
            .collect(),
    })
}
