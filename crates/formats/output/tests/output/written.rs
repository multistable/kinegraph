// SPDX-License-Identifier: Apache-2.0
//! What the published language's types write, against the schemas that the crate writes from them. The values are the graphs crate's, whose own test holds the exact JSON that they write.

use graphs::{LockFile, One};
use serde_json::Value;

use crate::schemas::File;
use crate::values;

/// Returns what a value writes as JSON.
fn written<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// A document that the types write passes its schema, bare and at every depth.
///
/// Scenario: a document of one trigger, a document with a retry, an expression, a predicate of each form, an edge and a message edge, each with every field that may be left out left out, and a document with every field given and each value of each closed set, are written as JSON.
///
/// Expected behavior:
/// - each passes the document's schema.
#[test]
fn a_document_that_the_types_write_passes_its_schema() {
    assert_eq!(
        File::Document.complaints(&written(&values::bare_document())),
        Ok(Vec::new())
    );
    assert_eq!(
        File::Document.complaints(&written(&values::document())),
        Ok(Vec::new())
    );
    assert_eq!(
        File::Document.complaints(&written(&values::full_document())),
        Ok(Vec::new())
    );
}

/// A manifest of each shape that the types write passes its schema, alone and in a lock file.
///
/// Scenario: a bare effect, an effect with an example, a process that keeps a state, a mounted process, and a trigger, and one of each shape with every field given, are written as JSON, each alone and all as the kinds of a lock file.
///
/// Expected behavior:
/// - each passes the manifest's schema;
/// - the lock file passes the lock file's schema.
#[test]
fn a_manifest_that_the_types_write_passes_its_schema() {
    let [kept, mounted] = values::processes();
    let mut kinds = vec![
        values::bare_effect(),
        values::effect(),
        kept,
        mounted,
        values::trigger(),
    ];
    kinds.extend(values::full_manifests());
    let lock = LockFile {
        lock: One,
        kinds: kinds.clone(),
    };

    for manifest in &kinds {
        assert_eq!(
            File::Manifest.complaints(&written(manifest)),
            Ok(Vec::new())
        );
    }
    assert_eq!(File::Lock.complaints(&written(&lock)), Ok(Vec::new()));
}
