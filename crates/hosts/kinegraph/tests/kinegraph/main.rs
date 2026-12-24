// SPDX-License-Identifier: Apache-2.0
//! The built program, run as its caller runs it.

#[cfg(test)]
mod migrating;
#[cfg(test)]
mod routes;
#[cfg(test)]
mod running;
#[cfg(test)]
mod settings;
#[cfg(test)]
#[path = "../../../../utils/sqlite/tests/sqlite/files.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the program's tests give no busy time, and take its folders alone"
)]
mod shared;
#[cfg(test)]
mod starting;
#[cfg(test)]
mod stops;

use std::process::{Command, Output};

use serde_json::Value;

/// The committed schema of the answer of `describe`.
const SCHEMA: &str = include_str!("../../../../../contracts/schemas/describe.v1.json");

/// Runs the program with `words` and no variable, and returns its two streams and its exit.
fn run(words: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .env_clear()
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

/// Words that ask for nothing that the program does are refused with what to give, and a value of `--listen` that is no address with a port is refused as the setting's.
///
/// Scenario: the program is run with no word, with a word that it does not know, with a word after `describe`, with an option that `serve` does not have, with `--listen` and no value, with `--listen` twice, and with `--listen` and a port alone, an address alone, and a name.
///
/// Expected behavior:
/// - standard output is empty each time;
/// - standard error says the three commands, or, for each value of `--listen`, the refusal of `listen` from the option, with what to give;
/// - the program exits 2, `usage`, for the words, and 6, `invalid_input`, for each value of `--listen` (command line §4).
#[test]
fn other_words_are_refused_with_what_to_give() {
    const USAGE: &str = "usage: kinegraph describe\n       kinegraph serve [--config <file>] [--mode <mode>] [--listen <listen>]\n       kinegraph migrate [--config <file>] [--mode <mode>] [--listen <listen>]\n";
    const LISTEN: &str = "kinegraph: `listen` (option): Give `--listen` an IP address and a port, as `127.0.0.1:5463` or `[::1]:5463`.\n";
    let refused: [(&[&str], &str); 9] = [
        (&[], USAGE),
        (&["explain"], USAGE),
        (&["describe", "workflow.json"], USAGE),
        (&["serve", "--port", "80"], USAGE),
        (&["serve", "--listen"], USAGE),
        (&["serve", "--listen", "[::1]:1", "--listen=[::1]:2"], USAGE),
        (&["serve", "--listen", "5463"], LISTEN),
        (&["serve", "--listen", "127.0.0.1"], LISTEN),
        (&["serve", "--listen", "localhost:5463"], LISTEN),
    ];
    for (words, said) in refused {
        let ran = run(words).unwrap();

        assert_eq!(String::from_utf8(ran.stdout).unwrap(), "", "{words:?}");
        assert_eq!(String::from_utf8(ran.stderr).unwrap(), said, "{words:?}");
        let class = if said == USAGE { 2 } else { 6 };
        assert_eq!(ran.status.code(), Some(class), "{words:?}");
    }
}
