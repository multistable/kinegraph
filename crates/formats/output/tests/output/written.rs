// SPDX-License-Identifier: Apache-2.0
//! What the published language's types write, against the schemas that the crate writes from them. The exact JSON that they write is the graphs crate's own test.

use graphs::{
    Document, Effect, EffectPort, EffectPorts, KindName, KindRef, KindVersion, LockFile, Manifest,
    Name, Node, One, WorkflowName,
};
use serde_json::Map;

use crate::schemas::File;

/// A document that the types write passes its schema.
///
/// Scenario: a document of one trigger, with every field that may be left out left out, is written as JSON.
///
/// Expected behavior:
/// - it passes the document's schema.
#[test]
fn a_document_that_the_types_write_passes_its_schema() {
    let document = Document {
        kinegraph: One,
        name: WorkflowName("refunds".to_owned()),
        description: None,
        input_schema: None,
        nodes: vec![Node {
            id: Name("start".to_owned()),
            kind: KindRef("on_start@1".to_owned()),
            label: None,
            description: None,
            join: None,
            when: None,
            on_error: None,
            retry: None,
            timeout_seconds: None,
            connection: None,
            with: None,
        }],
        edges: None,
        messages: None,
        output: None,
    };

    let written = serde_json::to_value(&document).unwrap();

    assert_eq!(File::Document.complaints(&written), Ok(Vec::new()));
}

/// A manifest that the types write passes its schema, alone and in a lock file.
///
/// Scenario: a manifest of an effect is written as JSON, alone and as the one kind of a lock file.
///
/// Expected behavior:
/// - it passes the manifest's schema;
/// - the lock file passes the lock file's schema.
#[test]
fn a_manifest_that_the_types_write_passes_its_schema() {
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

    assert_eq!(File::Manifest.complaints(&written), Ok(Vec::new()));
    assert_eq!(
        File::Lock.complaints(&serde_json::to_value(&lock).unwrap()),
        Ok(Vec::new())
    );
}
