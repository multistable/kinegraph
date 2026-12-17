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
