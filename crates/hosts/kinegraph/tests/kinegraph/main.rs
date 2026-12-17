// SPDX-License-Identifier: Apache-2.0
//! The built program, run as its caller runs it.

use std::process::{Command, Output};

use serde_json::Value;

/// The committed schema of the answer of `describe`.
const SCHEMA: &str = include_str!("../../../../../contracts/schemas/describe.v1.json");

/// Runs the program with `words`, and returns its two streams and its exit.
fn run(words: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .output()
}

/// `describe` prints the program's name, its version and its contexts, as one line of JSON.
///
/// Scenario: the program is run with the word `describe`.
///
/// Expected behavior:
/// - standard output is exactly the one line, its fields in their order;
/// - standard error is empty, and the program exits 0;
/// - the line is valid against the committed schema.
#[test]
fn describe_prints_one_line_that_meets_the_schema() {
    let ran = run(&["describe"]).unwrap();

    let line = String::from_utf8(ran.stdout).unwrap();
    assert_eq!(
        line,
        concat!(
            r#"{"name":"kinegraph","version":""#,
            env!("CARGO_PKG_VERSION"),
            r#"","contexts":["intake","rehearsals","runs","releases","graphs","access"]}"#,
            "\n"
        )
    );
    assert_eq!(String::from_utf8(ran.stderr).unwrap(), "");
    assert_eq!(ran.status.code(), Some(0));
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    assert!(validator.is_valid(&serde_json::from_str(&line).unwrap()));
}

/// Words that name no command are refused with the command to give.
///
/// Scenario: the program is run with no word, with a word that it does not know, and with a word after `describe`.
///
/// Expected behavior, for each:
/// - standard output is empty;
/// - standard error is the one line `usage: kinegraph describe`;
/// - the program exits 2.
#[test]
fn other_words_are_refused_with_the_command_to_give() {
    let refused: [&[&str]; 3] = [&[], &["explain"], &["describe", "workflow.json"]];
    for words in refused {
        let ran = run(words).unwrap();

        assert_eq!(String::from_utf8(ran.stdout).unwrap(), "", "{words:?}");
        assert_eq!(
            String::from_utf8(ran.stderr).unwrap(),
            "usage: kinegraph describe\n",
            "{words:?}"
        );
        assert_eq!(ran.status.code(), Some(2), "{words:?}");
    }
}
