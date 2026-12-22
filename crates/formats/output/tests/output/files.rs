// SPDX-License-Identifier: Apache-2.0
//! The committed files against the types that they are written from.

use kinegraph_output::{Generated, generated, scenario_schema};
use pointer::Pointer;

/// The schema of a scenario, as the repository holds it.
const SCENARIO: &str = include_str!("../../../../../contracts/schemas/scenario.v1.json");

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
/// - there are twelve: the schemas of `describe`, of a document, of a manifest, of a lock file, of a problem, of the list of reasons, of a run's record, of what a rehearsal gives with a scenario's refusal, of a scenario, of what `whoami` answers and of the worker's calls, each under `contracts/schemas/`, and the list of reasons itself;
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
            "contracts/schemas/rehearsal.v1.json",
            "contracts/schemas/scenario.v1.json",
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

/// Returns the pointers, from `at` down, at which a file's value holds a text with a mark of a doc comment's example: a fence, of backticks or of tildes, wherever it stands; a line that opens with four spaces or a tab, as an indented block does; or the heading of the examples, `# Example` or `# Examples`.
fn examples(value: &serde_json::Value, at: &Pointer) -> Vec<Pointer> {
    match value {
        serde_json::Value::String(text) => {
            let fenced = text.contains("```") || text.contains("~~~");
            let marked = text.lines().any(|line| {
                line.starts_with("    ") || line.starts_with('\t') || line.starts_with("# Example")
            });
            if fenced || marked {
                vec![at.clone()]
            } else {
                Vec::new()
            }
        }
        serde_json::Value::Object(object) => object
            .iter()
            .flat_map(|(key, member)| examples(member, &at.key(key)))
            .collect(),
        serde_json::Value::Array(items) => items
            .iter()
            .enumerate()
            .flat_map(|(index, item)| examples(item, &at.index(index)))
            .collect(),
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {
            Vec::new()
        }
    }
}

/// No generated file carries an example of a doc comment, which a type's own doc comment would bring into the description that its schema states.
///
/// Scenario: every text of every file that the crate generates is read for the marks of a doc comment's example: a fence, of backticks or of tildes, wherever it stands; a line that opens with four spaces or a tab; and the heading `# Example` or `# Examples`. Then five descriptions are read the same way, each with one mark alone: a fence of backticks, a fence of tildes, an indented block, the heading, and a fence inside a list's item.
///
/// Expected behavior:
/// - no file holds a mark;
/// - each of the five is found, at its place.
#[test]
fn no_generated_file_holds_an_example_of_a_doc_comment() {
    for file in generated() {
        let value: serde_json::Value = serde_json::from_str(&file.text).unwrap();

        assert_eq!(
            examples(&value, &Pointer::root()),
            Vec::<Pointer>::new(),
            "{}: move the example off the type's own doc comment, to a method's or to its module's",
            file.path
        );
    }

    let described = |text: &str| {
        let schema = serde_json::json!({"$defs": {"A": {"description": text}}});
        examples(&schema, &Pointer::root())
    };
    for planted in [
        "Why.\n\n```\nlet one = 1;\n```",
        "Why.\n\n~~~\nlet one = 1;\n~~~",
        "Why.\n\n    let one = 1;",
        "Why.\n\n# Example\n\nSee the module.",
        "Why.\n\n1. ```\n   let one = 1;\n   ```",
    ] {
        assert_eq!(
            described(planted),
            [Pointer::root().key("$defs").key("A").key("description")],
            "{planted}"
        );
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

/// The schema that a scenario is held to as a rehearsal reads it is the one that its committed file states.
///
/// Scenario: `scenario_schema` is read, and the committed `contracts/schemas/scenario.v1.json` is parsed as JSON.
///
/// Expected behavior:
/// - the two are the same value.
#[test]
fn a_scenario_is_read_against_the_schema_that_its_file_states() {
    let committed: serde_json::Value = serde_json::from_str(SCENARIO).unwrap();
    assert_eq!(scenario_schema(), committed);
}
