// SPDX-License-Identifier: Apache-2.0
//! What the built program answers from its tree, each as one line on standard output with nothing on standard error: `describe`, `--help`, the listing, `--version`, and the refusals of its words (command line §1, §5, §7).

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::process::{Command, Output};

use serde_json::{Value, json};

use crate::run;

/// The committed schema of the line.
const LINE: &str = include_str!("../../../../../contracts/schemas/line.v1.json");

/// The committed schema of the program's description, which the server answers at `GET /v1/describe`.
const PROGRAM: &str = include_str!("../../../../../contracts/schemas/describe.v1.json");

/// Returns whether `value` passes the committed schema `schema`.
fn passes(schema: &str, value: &Value) -> bool {
    let schema: Value = serde_json::from_str(schema).unwrap();
    jsonschema::validator_for(&schema).unwrap().is_valid(value)
}

/// Returns the one line that `ran` printed, read as JSON, and its exit, once its standard output is found to be one line that passes the line's schema and its standard error to be empty.
fn line_of(ran: &Output) -> (Value, Option<i32>) {
    let printed = String::from_utf8(ran.stdout.clone()).unwrap();
    assert_eq!(printed.matches('\n').count(), 1, "{printed}");
    assert!(printed.ends_with('\n'), "{printed}");
    assert_eq!(String::from_utf8(ran.stderr.clone()).unwrap(), "");
    let line: Value = serde_json::from_str(&printed).unwrap();
    assert!(passes(LINE, &line), "{printed}");
    (line, ran.status.code())
}

/// Returns the line that the program prints for `words`, and its exit.
fn line(words: &[&str]) -> (Value, Option<i32>) {
    line_of(&run(words).unwrap())
}

/// Returns the commands of the next actions of `line`.
fn commands(line: &Value) -> Vec<&str> {
    (line["next_actions"].as_array().unwrap().iter())
        .map(|action| action["command"].as_str().unwrap())
        .collect()
}

/// `describe` prints its line, whose result holds the program's name, its version, its licence and its contexts under `program`, as the server answers them.
///
/// Scenario: the program is run with the word `describe`.
///
/// Expected behavior:
/// - it prints one line that passes the line's schema, and nothing on standard error, and exits 0;
/// - its `command` is `kinegraph describe`, and its `args` `{}`;
/// - its `program` is exactly the four fields, in their order, and passes the committed schema of the description;
/// - its next actions describe `serve`, `migrate` and `describe`, in the order of the tree.
#[test]
fn describe_prints_its_line_with_the_programs_description() {
    let (line, exit) = line(&["describe"]);

    assert_eq!(exit, Some(0));
    assert_eq!(
        (&line["command"], &line["args"]),
        (&json!("kinegraph describe"), &json!({}))
    );
    let program = &line["result"]["program"];
    assert_eq!(
        serde_json::to_string(program).unwrap(),
        concat!(
            r#"{"name":"kinegraph","version":""#,
            env!("CARGO_PKG_VERSION"),
            r#"","licence":""#,
            env!("CARGO_PKG_LICENSE"),
            r#"","contexts":["intake","rehearsals","runs","releases","graphs","access"]}"#,
        )
    );
    assert!(passes(PROGRAM, program));
    assert_eq!(
        commands(&line),
        [
            "kinegraph describe serve",
            "kinegraph describe migrate",
            "kinegraph describe describe"
        ]
    );
}

/// `describe <path>` and `<path> --help` print the description of the leaf, and `--help` alone the program's, each as `describe` prints it, with the time that each leaf that finishes states.
///
/// Scenario: the program is run with `describe serve`, `serve --help`, `describe migrate`, `migrate --help`, `describe describe` and `describe --help`; then with `--help` alone.
///
/// Expected behavior:
/// - each line's `command` is `kinegraph describe`, its `args` the path as `name`, its result the leaf under `leaf`, the same for the two words of a leaf, and its next action describes the program; each exits 0;
/// - `serve` stays and writes `ready`, `heartbeat` and `end`; `migrate` finishes within 300 seconds, and `describe` within 10;
/// - `--help` alone prints the line that `describe` prints.
#[test]
fn a_leafs_path_is_described_and_help_is_answered_as_describe_is() {
    for (path, lasting) in [
        (
            "serve",
            json!({"stays": true, "events": ["ready", "heartbeat", "end"]}),
        ),
        ("migrate", json!({"stays": false, "timeout_seconds": 300})),
        ("describe", json!({"stays": false, "timeout_seconds": 10})),
    ] {
        let (described, exit) = line(&["describe", path]);
        let (helped, helped_exit) = line(&[path, "--help"]);

        assert_eq!((exit, helped_exit), (Some(0), Some(0)), "{path}");
        assert_eq!(described, helped, "{path}");
        assert_eq!(described["command"], "kinegraph describe", "{path}");
        assert_eq!(described["args"], json!({"name": path}), "{path}");
        let leaf = &described["result"]["leaf"];
        assert_eq!(leaf["path"], path);
        for (field, value) in lasting.as_object().unwrap() {
            assert_eq!(&leaf[field], value, "{path} {field}");
        }
        assert_eq!(commands(&described), ["kinegraph describe"], "{path}");
    }
    assert_eq!(line(&["--help"]), line(&["describe"]));
}

/// The bare program lists its first words, in the groups of command line §8, each with its leaf's description, and so it does given `--verbose` alone.
///
/// Scenario: the program is run with no word, then with `--verbose` alone.
///
/// Expected behavior:
/// - each line's `command` is `kinegraph`, its `args` `{}`, and it exits 0;
/// - its result holds two groups: `serve` and `migrate`, of whoever runs a server, then `describe`, each with the description that `describe <path>` gives it;
/// - its next actions describe `serve`, the first item, then the program;
/// - the two lines are the same.
#[test]
fn the_bare_program_lists_its_first_words_in_their_groups() {
    let (listed, exit) = line(&[]);

    assert_eq!(exit, Some(0));
    assert_eq!(
        (&listed["command"], &listed["args"]),
        (&json!("kinegraph"), &json!({}))
    );
    let word = |path: &str| {
        let (described, _) = line(&["describe", path]);
        json!({"word": path, "description": described["result"]["leaf"]["description"]})
    };
    assert_eq!(
        listed["result"],
        json!({"groups": [
            {"first_words": [word("serve"), word("migrate")]},
            {"first_words": [word("describe")]},
        ]})
    );
    assert_eq!(
        commands(&listed),
        ["kinegraph describe serve", "kinegraph describe"]
    );
    assert_eq!(line(&["--verbose"]), (listed, exit));
}

/// `--version` prints the program's version, with the next action that describes the program.
///
/// Scenario: the program is run with `--version`.
///
/// Expected behavior:
/// - its line's `command` is `kinegraph`, its `args` `{}`, its result the program's version, and its next action describes the program; it exits 0.
#[test]
fn the_version_is_printed_as_its_line() {
    let (line, exit) = line(&["--version"]);

    assert_eq!(exit, Some(0));
    assert_eq!(
        (&line["command"], &line["args"]),
        (&json!("kinegraph"), &json!({}))
    );
    assert_eq!(
        line["result"],
        json!({"version": env!("CARGO_PKG_VERSION")})
    );
    assert_eq!(commands(&line), ["kinegraph describe"]);
}

/// Words that name no leaf, an option that a leaf lacks, a value that is missing or given twice, and a word that is not text are each refused in a line, and exit 2.
///
/// Scenario: the program is run with `explain`; with `describe workflow.json`; with `serve --port 80`; with `serve --listen` and no value; with `--listen` given twice; and with a word whose one byte is not UTF-8.
///
/// Expected behavior:
/// - each prints one line that passes the line's schema, with nothing on standard error, and exits 2, `usage`;
/// - `explain` is `unknown_leaf` of the word, led by the nearest path; `describe workflow.json` is `describe`'s `unknown_leaf` of the name, which its `args` hold;
/// - `--port` is `unknown_option`, with the three options of `serve` nearest to it, and opens with `serve`'s first example;
/// - the missing value and the second `--listen` are `invalid_argument` of `--listen`;
/// - the word that is not text is `invalid_word` of the first word.
#[test]
fn words_that_the_tree_does_not_take_are_refused_in_a_line() {
    let refused = |words: &[&str]| {
        let (line, exit) = line(words);
        assert_eq!(exit, Some(2), "{words:?}");
        assert_eq!(line["ok"], false, "{words:?}");
        line
    };

    let explain = refused(&["explain"]);
    assert_eq!(explain["error"]["reason"], "unknown_leaf");
    assert_eq!(explain["error"]["details"], json!({"words": "explain"}));
    assert_eq!(commands(&explain).last(), Some(&"kinegraph describe"));
    let named = refused(&["describe", "workflow.json"]);
    assert_eq!(
        (&named["command"], &named["args"]),
        (
            &json!("kinegraph describe"),
            &json!({"name": "workflow.json"})
        )
    );
    assert_eq!(named["error"]["details"], json!({"words": "workflow.json"}));
    let port = refused(&["serve", "--port", "80"]);
    assert_eq!(port["error"]["reason"], "unknown_option");
    assert_eq!(port["error"]["details"]["option"], "--port");
    assert_eq!(
        port["error"]["details"]["closest"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(commands(&port)[0], "kinegraph serve");
    for words in [
        &["serve", "--listen"][..],
        &["serve", "--listen", "[::1]:1", "--listen=[::1]:2"],
    ] {
        let listen = refused(words);
        assert_eq!(listen["error"]["reason"], "invalid_argument", "{words:?}");
        assert_eq!(
            listen["error"]["details"]["argument"], "--listen",
            "{words:?}"
        );
    }
    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg(OsString::from_vec(vec![0xff]))
        .env_clear()
        .output()
        .unwrap();
    let (word, exit) = line_of(&ran);
    assert_eq!(exit, Some(2));
    assert_eq!(word["error"]["reason"], "invalid_word");
    assert_eq!(word["error"]["details"], json!({"index": 1}));
}
