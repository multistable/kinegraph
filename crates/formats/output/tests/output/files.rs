// SPDX-License-Identifier: Apache-2.0
//! The committed files against the types that they are written from.

use kinegraph_output::{Generated, generated};
use pointer::Pointer;

/// The schema of `describe`, as the repository holds it.
const DESCRIBE: &str = include_str!("../../../../../contracts/schemas/describe.v1.json");

/// Returns the file that the crate generates for `describe`, the first that it lists.
fn describe() -> Option<Generated> {
    generated().into_iter().next()
}

/// The committed schema of `describe` is what its type says now.
///
/// Scenario: the file that the crate generates is compared with the one in the repository.
///
/// Expected behavior:
/// - its path is `contracts/schemas/describe.v1.json`;
/// - the committed text is not stale.
#[test]
fn the_committed_schema_is_what_the_type_says() {
    let file = describe().unwrap();

    assert_eq!(file.path, "contracts/schemas/describe.v1.json");
    assert!(
        !file.stale(Some(DESCRIBE)),
        "run `cargo run --package kinegraph-output --example schemas`, and commit what it writes"
    );
}

/// A schema that was edited by hand, or left behind by a change of its type, is stale.
///
/// Scenario: the committed schema is planted with one fault at a time: a field's name changed, the last line feed lost, and no file at all.
///
/// Expected behavior:
/// - each is stale.
#[test]
fn a_planted_schema_is_stale() {
    let file = describe().unwrap();
    let renamed = DESCRIBE.replace("\"version\"", "\"release\"");
    assert_ne!(renamed, DESCRIBE);

    assert!(file.stale(Some(&renamed)));
    assert!(file.stale(Some(DESCRIBE.trim_end())));
    assert!(file.stale(None));
}

/// Every committed file is what its type says now, and each lies under `contracts/`.
///
/// Scenario: each file that the crate generates is compared with the one at its path in the repository.
///
/// Expected behavior:
/// - there are ten: the schemas of `describe`, of a document, of a manifest, of a lock file, of a problem, of the list of reasons, of a run's record, of what `whoami` answers and of the worker's calls, each under `contracts/schemas/`, and the list of reasons itself;
/// - no committed file is stale.
#[test]
fn every_committed_file_is_what_its_type_says() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let files = generated();

    let paths: Vec<_> = files.iter().map(|file| file.path).collect();
    assert_eq!(
        paths,
        [
            "contracts/schemas/describe.v1.json",
            "contracts/schemas/document.v1.json",
            "contracts/schemas/manifest.v1.json",
            "contracts/schemas/lock.v1.json",
            "contracts/schemas/problem.v1.json",
            "contracts/schemas/reasons.v1.json",
            "contracts/schemas/record.v1.json",
            "contracts/schemas/whoami.v1.json",
            "contracts/schemas/worker.v1.json",
            "contracts/reasons.json",
        ]
    );
    for file in files {
        let committed = std::fs::read_to_string(root.join(file.path)).ok();
        assert!(
            !file.stale(committed.as_deref()),
            "{} is stale: run `cargo run --package kinegraph-output --example schemas`, and commit what it writes",
            file.path
        );
    }
}

/// Returns the pointers, from `at` down, at which a schema holds the keyword `format`.
fn formats(schema: &serde_json::Value, at: &Pointer) -> Vec<Pointer> {
    match schema {
        serde_json::Value::Object(object) => object
            .iter()
            .flat_map(|(key, value)| {
                let here = at.key(key);
                let mut found = formats(value, &here);
                if key == "format" && value.is_string() {
                    found.push(here);
                }
                found
            })
            .collect(),
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .flat_map(|(index, item)| formats(item, &at.index(index)))
            .collect(),
        serde_json::Value::Null
        | serde_json::Value::Bool(_)
        | serde_json::Value::Number(_)
        | serde_json::Value::String(_) => Vec::new(),
    }
}

/// No generated file carries a Rust example, which a type's own doc comment would bring into the description that its schema states.
///
/// Scenario: every file that the crate generates is searched for a fenced block and for the heading of a doc comment's examples.
///
/// Expected behavior:
/// - no file holds either.
#[test]
fn no_generated_file_holds_a_rust_example() {
    for file in generated() {
        for mark in ["```", "# Examples"] {
            assert!(
                !file.text.contains(mark),
                "{} holds `{mark}`: move the example off the type's own doc comment, to a method's or to its module's",
                file.path
            );
        }
    }
}

/// No generated schema asserts a `format`, which the engine never asserts.
///
/// Scenario: every schema that the crate generates is searched for the keyword `format`.
///
/// Expected behavior:
/// - no schema holds it, at any depth.
#[test]
fn no_schema_asserts_a_format() {
    for file in generated() {
        let schema: serde_json::Value = serde_json::from_str(&file.text).unwrap();

        assert_eq!(
            formats(&schema, &Pointer::root()),
            Vec::<Pointer>::new(),
            "{}",
            file.path
        );
    }
}
