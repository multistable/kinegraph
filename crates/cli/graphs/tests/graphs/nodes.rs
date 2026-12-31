// SPDX-License-Identifier: Apache-2.0
//! What the check of one file gives of its document's nodes, for whoever writes a scenario of it (scenario §2): each by its id with what a scenario says of it, or what `check` of the file would be refused as.

use std::fs;

use kinegraph_cli_graphs::{NodeWork, checked_nodes};
use output::ProgramRefusal;
use serde_json::{Value, json};

use crate::aids::{LOCK, at, coloured, found, refunding, written};
use crate::shared::folder;

/// A document's nodes are given in its order, each with what a scenario says of it: a trigger, whether it maps its event; an effect, that it takes an answer; a mounted process, that it takes emissions; and the machine's own work and a receive, that each takes nothing.
///
/// Scenario: a document of two starts, the second of which maps its event, a wait, a transform, a refund, an effect, the packing of an order, a mounted process, and a receive stands beside the lock file of the refund's kind and the packing's.
///
/// Expected behavior:
/// - the seven are given in the document's order: a trigger that maps nothing, one that maps, two of the machine's own work, an effect, a process, and one that takes no stand-in, as the machine's own work takes none.
#[test]
fn a_documents_nodes_are_given_with_their_work() {
    let folder = folder("adnagwtw");
    let mut lock: Value = serde_json::from_str(LOCK).unwrap();
    lock["kinds"].as_array_mut().unwrap().push(json!({
        "manifest": 1,
        "kind": "shop.pack",
        "version": "1",
        "shape": "process",
        "description": "Pack an order.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"packed": {"closes": true, "schema": {"type": "object"}}},
        "runner": "temporal",
        "timeout_seconds": 60
    }));
    written(&folder, "kinds.lock.json", lock.to_string());
    let document = r#"{"kinegraph":1,"name":"refunds","nodes":[
        {"id":"start","kind":"on_start@1"},
        {"id":"mapped","kind":"on_start@1","with":{"event_schema":{"type":"object"},"input_mapping":{}}},
        {"id":"pause","kind":"wait@1","join":"any_success","with":{"duration_seconds":60}},
        {"id":"note","kind":"transform@1","with":{"value":1}},
        {"id":"refund","kind":"shop.refund@1","with":{"order_id":"o1"}},
        {"id":"pack","kind":"shop.pack@1"},
        {"id":"asked","kind":"receive@1","with":{"name":"nudge"}}
    ],"edges":[{"from":"start","to":"pause"},{"from":"mapped","to":"pause"},{"from":"pause","to":"note"},{"from":"note","to":"refund"},{"from":"refund","to":"pack"}]}"#;
    let path = written(&folder, "refunds.workflow.json", document);

    let nodes = checked_nodes(&fs::canonicalize(path).unwrap()).unwrap();

    let expected = [
        ("start", NodeWork::Trigger { maps: false }),
        ("mapped", NodeWork::Trigger { maps: true }),
        ("pause", NodeWork::Own),
        ("note", NodeWork::Own),
        ("refund", NodeWork::Effect),
        ("pack", NodeWork::Process),
        ("asked", NodeWork::Own),
    ];
    assert_eq!(nodes, expected.map(|(id, work)| (id.to_owned(), work)));
}

/// A document that `check` refuses gives no nodes, and is refused as `check` of it is: with its findings, with those of the lock file of its own folder, or as a file that does not stand.
///
/// Scenario: a document with a field that it does not take; one that names a kind, in a folder with no lock file, while the folder above it holds one; one beside a lock file that is not one; and a path at which nothing stands.
///
/// Expected behavior:
/// - the first three are `document_refused`, with the finding of the field, of the kind and of the lock file;
/// - the last is `no_file`.
#[test]
fn a_document_that_check_refuses_gives_no_nodes() {
    let folder = fs::canonicalize(folder("adtcrgnn")).unwrap();
    written(&folder, "kinds.lock.json", LOCK);
    let red = written(&folder, "red.workflow.json", coloured("red"));
    let alone = written(&folder, "alone/refunds.workflow.json", refunding("refunds"));
    let beside = written(
        &folder,
        "beside/refunds.workflow.json",
        refunding("refunds"),
    );
    let lock = written(&folder, "beside/kinds.lock.json", "{}");

    let of = |path: &std::path::Path| {
        let (_, findings) = found(&checked_nodes(path).unwrap_err());
        findings
    };
    assert_eq!(of(&red), [(at(&red), "field_not_taken")]);
    assert!(of(&alone).iter().all(|(file, _)| *file == at(&alone)));
    assert!(of(&beside).iter().any(|(file, _)| *file == at(&lock)));
    let none = checked_nodes(&folder.join("none.json")).unwrap_err();
    assert!(matches!(none, ProgramRefusal::NoFile(_)), "{none:?}");
}
