// SPDX-License-Identifier: Apache-2.0
//! The built program, run as its caller runs it.

#[cfg(test)]
mod routes;
#[cfg(test)]
mod running;
#[cfg(test)]
mod stops;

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

/// `describe` prints the program's name, its version, its licence and its contexts, as one line of JSON.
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
            r#"","licence":""#,
            env!("CARGO_PKG_LICENSE"),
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

/// Words that ask for nothing that the program does are refused with what to give.
///
/// Scenario: the program is run with no word, with a word that it does not know, with a word after `describe`, with an option that `serve` does not have, with `--listen` and no value, and with `--listen` and a port alone, an address alone, and a name.
///
/// Expected behavior:
/// - standard output is empty each time;
/// - standard error says the two commands, or, for each value of `--listen`, what was given and what to give;
/// - the program exits 2 each time.
#[test]
fn other_words_are_refused_with_what_to_give() {
    const USAGE: &str =
        "usage: kinegraph describe\n       kinegraph serve [--listen <address>:<port>]\n";
    // Each with what it gives `--listen`, where that is what is refused.
    let refused: [(&[&str], Option<&str>); 8] = [
        (&[], None),
        (&["explain"], None),
        (&["describe", "workflow.json"], None),
        (&["serve", "--port", "80"], None),
        (&["serve", "--listen"], None),
        (&["serve", "--listen", "5463"], Some("5463")),
        (&["serve", "--listen", "127.0.0.1"], Some("127.0.0.1")),
        (
            &["serve", "--listen", "localhost:5463"],
            Some("localhost:5463"),
        ),
    ];
    for (words, given) in refused {
        let said = match given {
            None => USAGE.to_owned(),
            Some(given) => format!(
                "kinegraph: `--listen` takes an address and a port, such as `127.0.0.1:5463` or `[::1]:5463`, and not `{given}`\n"
            ),
        };
        let ran = run(words).unwrap();

        assert_eq!(String::from_utf8(ran.stdout).unwrap(), "", "{words:?}");
        assert_eq!(String::from_utf8(ran.stderr).unwrap(), said, "{words:?}");
        assert_eq!(ran.status.code(), Some(2), "{words:?}");
    }
}
