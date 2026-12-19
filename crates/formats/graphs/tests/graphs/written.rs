// SPDX-License-Identifier: Apache-2.0
//! What the types write: the JSON of a file, with what is not given left out.

use kinegraph_graphs::{
    Document, Effect, EffectPort, EffectPorts, KindName, KindRef, KindVersion, LockFile, Manifest,
    Name, Node, One, WorkflowName,
};
use serde_json::{Map, json};

/// A node with its id and kind alone.
fn node(id: &str, kind: &str) -> Node {
    Node {
        id: Name(id.to_owned()),
        kind: KindRef(kind.to_owned()),
        label: None,
        description: None,
        join: None,
        when: None,
        on_error: None,
        retry: None,
        timeout_seconds: None,
        connection: None,
        with: None,
    }
}

/// A document that the types write leaves out what is not given.
///
/// Scenario: a document of one trigger, with every field that may be left out left out, is written as JSON.
///
/// Expected behavior:
/// - the JSON holds the version as `1`, the name and the node, and nothing else.
#[test]
fn a_document_that_the_types_write_leaves_out_what_is_not_given() {
    let document = Document {
        kinegraph: One,
        name: WorkflowName("refunds".to_owned()),
        description: None,
        input_schema: None,
        nodes: vec![node("start", "on_start@1")],
        edges: None,
        messages: None,
        output: None,
    };

    let written = serde_json::to_value(&document).unwrap();

    assert_eq!(
        written,
        json!({"kinegraph": 1, "name": "refunds", "nodes": [{"id": "start", "kind": "on_start@1"}]})
    );
}

/// A manifest that the types write says its shape, alone and in a lock file.
///
/// Scenario: a manifest of an effect is written as JSON, alone and as the one kind of a lock file.
///
/// Expected behavior:
/// - the manifest holds `shape` as `effect`, the version of its format as `1`, and what was given, and nothing else;
/// - the lock file holds `lock` as `1` and the manifest as its one kind.
#[test]
fn a_manifest_that_the_types_write_says_its_shape() {
    let manifest = Manifest::Effect(Effect {
        manifest: One,
        kind: KindName("shop.refund".to_owned()),
        version: KindVersion("1".to_owned()),
        description: "Refund an order.".to_owned(),
        config: Map::new(),
        ports: EffectPorts {
            main: EffectPort { schema: Map::new() },
        },
        retry: None,
        timeout_seconds: None,
        connection: None,
        examples: None,
    });
    let lock = LockFile {
        lock: One,
        kinds: vec![manifest.clone()],
    };

    let written = serde_json::to_value(&manifest).unwrap();

    assert_eq!(
        written,
        json!({
            "shape": "effect", "manifest": 1, "kind": "shop.refund", "version": "1",
            "description": "Refund an order.", "config": {}, "ports": {"main": {"schema": {}}}
        })
    );
    assert_eq!(
        serde_json::to_value(&lock).unwrap(),
        json!({"lock": 1, "kinds": [written]})
    );
}
