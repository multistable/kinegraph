// SPDX-License-Identifier: Apache-2.0
//! The committed files against the types that they are written from.

use kinegraph_output::{Generated, generated};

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

/// Every committed schema is what its type says now, and each lies under `contracts/schemas/`.
///
/// Scenario: each file that the crate generates is compared with the one at its path in the repository.
///
/// Expected behavior:
/// - there are four: the schemas of `describe`, of a document, of a manifest and of a lock file;
/// - each path is under `contracts/schemas/`;
/// - no committed file is stale.
#[test]
fn every_committed_schema_is_what_its_type_says() {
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
