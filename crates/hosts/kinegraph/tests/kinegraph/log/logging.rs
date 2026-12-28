// SPDX-License-Identifier: Apache-2.0
//! The program's log on its standard error, through the built program (command line §1 item 4, security §4): nothing where nothing goes wrong, whatever `RUST_LOG` holds; one line of `at`, `level` and `text`, in that order, where the system refuses the line's write, at the level that `KINEGRAPH_LOG` or `--verbose` gives; a value of `KINEGRAPH_LOG` outside the four, refused in the command line's order; and a file that the settings name, said without its path or the system's words.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::{Value, json};

use crate::logged::logged;
use crate::running::{PATIENCE, Running, within};
use crate::shared::folder;

/// What the log says where the system refuses the write of the line.
const REFUSED: &str = "the line was not written: broken_pipe";

/// Runs the program with `words` in the folder `at`, with no variable but `variables`, and returns its two streams and its exit.
fn ran(at: &Path, words: &[&str], variables: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .env_clear()
        .envs(variables.iter().copied())
        .current_dir(at)
        .output()
        .unwrap()
}

/// Runs the program as [`ran`] does, with its standard output on a pipe whose reader has gone, so that the system refuses the write of its line, and returns its standard error and its exit.
fn unread(at: &Path, words: &[&str], variables: &[(&str, &str)]) -> Output {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .env_clear()
        .envs(variables.iter().copied())
        .current_dir(at)
        .stdout(writer)
        .output()
        .unwrap()
}

/// Where nothing goes wrong, the program writes nothing on standard error, whatever `RUST_LOG` holds: what a library would write of itself is not written.
///
/// Scenario: `--version`, no word, and `check` of a document that passes, each run with no variable, then with `RUST_LOG` holding `debug`.
///
/// Expected behavior:
/// - standard error is empty each time, and each exits 0.
#[test]
fn where_nothing_goes_wrong_nothing_is_written() {
    let at = folder("logging-quiet");
    std::fs::write(
        at.join("d.workflow.json"),
        r#"{"kinegraph":1,"name":"d","nodes":[{"id":"start","kind":"on_start@1"}],"edges":[]}"#,
    )
    .unwrap();
    let words: [&[&str]; 3] = [&["--version"], &[], &["check", "d.workflow.json"]];

    for variables in [&[][..], &[("RUST_LOG", "debug")]] {
        for words in words {
            let ran = ran(&at, words, variables);

            let said = (String::from_utf8_lossy(&ran.stderr), ran.status.code());
            assert_eq!(said, ("".into(), Some(0)), "{words:?} {variables:?}");
        }
    }
}

/// A write of the line that the system refuses is one line of the log at `warn`, written at the level that `KINEGRAPH_LOG` gives, or at `debug` with `--verbose`, whatever `RUST_LOG` holds; and the program exits with the line's class.
///
/// Scenario: `--version` is run with its standard output on a pipe whose reader has gone: with no variable; with `KINEGRAPH_LOG` holding `error`, empty, `warn`, `info` and `debug`; with `error` and `--verbose`; and with `RUST_LOG` holding `off`, then `error`.
///
/// Expected behavior:
/// - with `error` alone, standard error is empty;
/// - each other time, it is one line of `at`, an instant, `level`, `warn`, and `text`, which says that the line was not written, by the kind of the system's error, `broken_pipe`;
/// - each exits 0.
#[test]
fn a_refused_write_of_the_line_is_one_line_at_warn_at_the_level_given() {
    let at = folder("logging-levels");
    let cases = [
        ("", None, 1),
        ("", Some(("KINEGRAPH_LOG", "error")), 0),
        ("", Some(("KINEGRAPH_LOG", "")), 1),
        ("", Some(("KINEGRAPH_LOG", "warn")), 1),
        ("", Some(("KINEGRAPH_LOG", "info")), 1),
        ("", Some(("KINEGRAPH_LOG", "debug")), 1),
        ("--verbose", Some(("KINEGRAPH_LOG", "error")), 1),
        ("", Some(("RUST_LOG", "off")), 1),
        ("", Some(("RUST_LOG", "error")), 1),
    ];

    for (more, variable, lines) in cases {
        let words: Vec<&str> = ["--version", more]
            .into_iter()
            .filter(|word| !word.is_empty())
            .collect();
        let variables: Vec<(&str, &str)> = variable.into_iter().collect();
        let ran = unread(&at, &words, &variables);

        let logged = (logged(&ran.stderr), ran.status.code());
        let expected = vec![("warn".to_owned(), REFUSED.to_owned()); lines];
        assert_eq!(logged, (expected, Some(0)), "{variables:?} {more:?}");
    }
}

/// A value of `KINEGRAPH_LOG` outside the four is refused as `invalid_variable` whatever the words ask, after the words are read and before `--help` and the variables of a leaf that asks a server; `--verbose` reads no variable.
///
/// Scenario: with `KINEGRAPH_LOG` holding `WARN`, `check`, `--version`, no word, `check --help`, `serve` and `dev` are run; then `--version --verbose`; then `chek`; then `runs read r1` with `KINEGRAPH_SERVER` holding no address too; then `describe check` with no variable.
///
/// Expected behavior:
/// - the first six are `invalid_variable` of `KINEGRAPH_LOG`, with what it is to hold, and exit 2;
/// - `describe check` lists `invalid_variable` among `check`'s reasons;
/// - `--version --verbose` is the version, and exits 0;
/// - `chek` is `unknown_leaf`;
/// - `runs read r1` is `invalid_variable` of `KINEGRAPH_LOG`, not of `KINEGRAPH_SERVER`;
/// - standard error is empty each time that `KINEGRAPH_LOG` holds `WARN`.
#[test]
fn a_value_outside_the_four_is_refused_in_the_command_line_s_order() {
    let at = folder("logging-refused");
    let bad = [("KINEGRAPH_LOG", "WARN")];
    let refused = |words: &[&str], variables: &[(&str, &str)]| {
        let ran = ran(&at, words, variables);
        let line: Value = serde_json::from_slice(&ran.stdout).unwrap();
        assert_eq!(String::from_utf8_lossy(&ran.stderr), "", "{words:?}");
        (line["error"].clone(), ran.status.code())
    };
    let invalid = json!({
        "reason": "invalid_variable",
        "details": {"variable": "KINEGRAPH_LOG", "expected": cli_log::EXPECTED},
    });

    let words: [&[&str]; 6] = [
        &["check"],
        &["--version"],
        &[],
        &["check", "--help"],
        &["serve"],
        &["dev"],
    ];
    for words in words {
        let (error, exit) = refused(words, &bad);
        let parts = json!({"reason": error["reason"], "details": error["details"]});
        assert_eq!((parts, exit), (invalid.clone(), Some(2)), "{words:?}");
    }
    let verbose = refused(&["--version", "--verbose"], &bad);
    let slip = refused(&["chek"], &bad);
    let both = [bad[0], ("KINEGRAPH_SERVER", "no-address")];
    let (server, _) = refused(&["runs", "read", "r1"], &both);

    let described = ran(&at, &["describe", "check"], &[]);
    let described: Value = serde_json::from_slice(&described.stdout).unwrap();
    let reasons = described["result"]["leaf"]["errors"].as_array().cloned();
    assert!(
        (reasons.iter().flatten()).any(|error| error["reason"] == "invalid_variable"),
        "{reasons:?}"
    );
    assert_eq!(verbose, (Value::Null, Some(0)));
    assert_eq!(slip.0["reason"], "unknown_leaf");
    assert_eq!(server["details"]["variable"], "KINEGRAPH_LOG");
}

/// A file that the settings name and that the system cannot read is said in the log by whose file it is alone: neither its path nor the system's words for it stand in the log.
///
/// Scenario: a server of the Temporal runner, which speaks TLS to Temporal, where nothing listens, is started with `runner.temporal.ca` naming `ca.pem` in a folder of the test's; once it says that it is ready, the folder is taken away, so that the system's words for the file's next reading are "No such file or directory"; its standard output is read all along, and the lines of its log are read until one says that the CA's file cannot be read.
///
/// Expected behavior:
/// - within the tests' patience, a line of the log, at `warn`, says that Temporal is not reached, since the CA's file cannot be read, and when it is tried again;
/// - no line of the log read by then holds the folder's name or the system's words.
#[test]
fn a_file_that_cannot_be_read_is_said_without_its_path_or_the_system_s_words() {
    let at = folder("logging-unread-ca");
    let held = at.join("kinegraph-taken-folder");
    std::fs::create_dir(&held).unwrap();
    let ca = held.join("ca.pem");
    std::fs::write(&ca, "no certificate").unwrap();
    let settings = at.join("temporal.toml");
    std::fs::write(
        &settings,
        format!(
            "[runner]\nkind = \"temporal\"\n\n[runner.temporal]\naddress = \"127.0.0.1:1\"\ntls = true\nca = {}\n",
            json!(ca.to_str().unwrap())
        ),
    )
    .unwrap();
    let words = [
        "--config",
        settings.to_str().unwrap(),
        "--listen",
        "127.0.0.1:0",
    ];
    let (mut running, _) = Running::ready_in(&at, &words);
    std::fs::remove_dir_all(&held).unwrap();
    let log = running.log();

    let mut lines: Vec<String> = Vec::new();
    let said = within(PATIENCE, || {
        lines.extend(log.try_iter());
        lines
            .iter()
            .any(|line| line.contains("the CA's file cannot be read"))
    });

    let all = lines.join("\n");
    assert!(
        said,
        "no line said that the CA's file cannot be read within {PATIENCE:?}: {all}"
    );
    let unread = "Temporal is not reached: the CA's file cannot be read; it is tried again in ";
    let logged = logged(all.as_bytes());
    assert!(
        (logged.iter()).any(|(level, text)| level == "warn" && text.starts_with(unread)),
        "{all}"
    );
    assert!(!all.contains("kinegraph-taken-folder"), "{all}");
    assert!(!all.contains("No such file"), "{all}");
}

/// `dev`'s refusal whose write the system refuses is said as any leaf's is: one line of the log at `warn`, and the program exits with the refusal's class.
///
/// Scenario: `dev` is run in a folder that holds no project file, with its standard output on a pipe whose reader has gone.
///
/// Expected behavior:
/// - standard error is one line, at `warn`, which says that the line was not written, by the kind of the system's error, `broken_pipe`;
/// - it exits 3.
#[test]
fn dev_s_refusal_that_is_not_written_is_one_line_at_warn() {
    let at = folder("logging-dev");

    let ran = unread(&at, &["dev"], &[]);

    let logged = (logged(&ran.stderr), ran.status.code());
    assert_eq!(
        logged,
        (vec![("warn".to_owned(), REFUSED.to_owned())], Some(3))
    );
}
