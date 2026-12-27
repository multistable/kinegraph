// SPDX-License-Identifier: Apache-2.0
//! What `test` says through the built program: where no reason names what it meets, a scenario that holds what this build does not carry out, in one line of the log, at `error`, whose text holds a file's name or a document's key as it is, whatever it holds (command line §1, §4, security §4); and one line, within its nesting, of a scenario that does not pass whose expectation nests deep (command line §1, §10).

use std::process::Command;

use serde_json::json;

use crate::lines::line;
use crate::logging::logged;
use crate::shared::folder;

/// A document whose run completes: a start, then a wait of a minute.
const PLAIN: &str = r#"{"kinegraph":1,"name":"d","nodes":[{"id":"start","kind":"on_start@1"},{"id":"pause","kind":"wait@1","with":{"duration_seconds":60}}],"edges":[{"from":"start","to":"pause"}]}"#;

/// A scenario that holds what this build does not carry out is said in one line of the log at `error`, whose text names the scenario's file, as the system resolves it, and the arrival by its pointer, with nothing on standard output, and the program exits 1.
///
/// Scenario: from a folder that holds a document whose run completes, and a scenario of it with one arrival, a request to stop, `test` is run.
///
/// Expected behavior:
/// - standard output is empty;
/// - standard error is one line of the log, at `error`, whose text names the scenario's file, as the system resolves it, and `/arrivals/0`;
/// - it exits 1.
#[test]
fn a_scenario_that_holds_what_this_build_does_not_carry_out_is_said_on_standard_error() {
    let at = folder("authoring-not-carried-out");
    std::fs::write(at.join("d.workflow.json"), PLAIN).unwrap();
    let scenario = at.join("a.scenario.json");
    std::fs::write(
        &scenario,
        r#"{"scenario":1,"name":"a","document":"d.workflow.json","arrivals":[{"stop":{}}]}"#,
    )
    .unwrap();

    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("test")
        .env_clear()
        .current_dir(&at)
        .output()
        .unwrap();

    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    let file = std::fs::canonicalize(&scenario).unwrap();
    let logged = logged(err.as_bytes());
    assert_eq!(out, "");
    assert_eq!(logged.len(), 1, "{err}");
    assert_eq!(logged[0].0, "error");
    assert!(logged[0].1.contains(&*file.to_string_lossy()), "{err}");
    assert!(logged[0].1.contains("`/arrivals/0`"), "{err}");
    assert_eq!(ran.status.code(), Some(1));
}

/// A scenario that does not pass, whose expectation would take the line deeper than anything read, is left out of `not_passed`'s scenarios, and the program answers one line.
///
/// Scenario: from a folder that holds a document whose run completes, and a scenario of it that expects of `pause` a token that holds at `/x` a list nested 248 deep, so that the entry's `expected` nests 250 deep, `test` is run.
///
/// Expected behavior:
/// - standard output is one line, and standard error is empty;
/// - the line is refused as `not_passed`, of none passed and 1 not, with no scenario;
/// - it exits 1.
#[test]
fn a_scenario_whose_expectation_nests_deep_is_one_line_of_not_passed() {
    let at = folder("authoring-nested-expectation");
    std::fs::write(at.join("d.workflow.json"), PLAIN).unwrap();
    let deep = format!("{}{}", "[".repeat(248), "]".repeat(248));
    std::fs::write(
        at.join("a.scenario.json"),
        format!(
            r#"{{"scenario":1,"name":"a","document":"d.workflow.json","expect":{{"tokens":[{{"node":"pause","holds":{{"/x":{deep}}}}}]}}}}"#
        ),
    )
    .unwrap();

    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("test")
        .env_clear()
        .current_dir(&at)
        .output()
        .unwrap();

    let said = line(&ran);
    assert_eq!(
        (&said["reason"], &said["details"]),
        (
            &json!("not_passed"),
            &json!({"passed": 0, "not_passed": 1, "scenarios": []})
        )
    );
    assert_eq!(ran.status.code(), Some(1));
}

/// What the log says of a scenario that holds what this build does not carry out is one line whatever its file is named: its text holds the file's path as it is, and the line writes each control character of it as its escape.
///
/// Scenario: from a folder that holds a document whose run completes, and a scenario of it named `a`, a line feed and `b.scenario.json`, with one arrival, a request to stop, `test` is run.
///
/// Expected behavior:
/// - standard output is empty;
/// - standard error is one line of the log, whose text names the scenario's file with its line feed as it is;
/// - it exits 1.
#[test]
fn a_scenario_whose_file_s_name_holds_a_line_feed_is_said_on_one_line() {
    let at = folder("authoring-line-feed-in-a-name");
    std::fs::write(at.join("d.workflow.json"), PLAIN).unwrap();
    std::fs::write(
        at.join("a\nb.scenario.json"),
        r#"{"scenario":1,"name":"a","document":"d.workflow.json","arrivals":[{"stop":{}}]}"#,
    )
    .unwrap();

    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("test")
        .env_clear()
        .current_dir(&at)
        .output()
        .unwrap();

    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    let logged = logged(err.as_bytes());
    assert_eq!(out, "");
    assert_eq!(logged.len(), 1, "{err}");
    assert!(logged[0].1.contains("a\nb.scenario.json"), "{err}");
    assert_eq!(ran.status.code(), Some(1));
}

/// What the log says of a document's place that this build does not carry out is one line whatever a key of the document holds: its text holds the place as it is, and the line writes each control character of it as its escape.
///
/// Scenario: from a folder that holds the lock file of `shop.refund@1`, whose configuration takes `headers`, an object that may be an expression at any position, a document whose refund reads a secret under the key of `headers` that is `x`, a line feed and `y`, and a scenario of it, `test` is run.
///
/// Expected behavior:
/// - standard output is empty;
/// - standard error is one line of the log, whose text names the place of that read with its line feed as it is;
/// - it exits 1.
#[test]
fn a_place_whose_key_holds_a_line_feed_is_said_on_one_line() {
    let at = folder("authoring-line-feed-in-a-key");
    std::fs::write(
        at.join("kinds.lock.json"),
        r#"{"lock":1,"kinds":[{"manifest":1,"kind":"shop.refund","version":"1","shape":"effect","description":"Refund an order.","config":{"type":"object","properties":{"order_id":{"type":"string"},"headers":{"type":"object","x-takes":"expression"}},"required":["order_id"],"additionalProperties":false},"ports":{"main":{"schema":{"type":"object"}}}}]}"#,
    )
    .unwrap();
    std::fs::write(
        at.join("d.workflow.json"),
        r#"{"kinegraph":1,"name":"d","nodes":[{"id":"start","kind":"on_start@1"},{"id":"refund","kind":"shop.refund@1","with":{"order_id":"o1","headers":{"x\ny":{"$expr":"secrets.k"}}}}],"edges":[{"from":"start","to":"refund"}]}"#,
    )
    .unwrap();
    std::fs::write(
        at.join("a.scenario.json"),
        r#"{"scenario":1,"name":"a","document":"d.workflow.json"}"#,
    )
    .unwrap();

    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("test")
        .env_clear()
        .current_dir(&at)
        .output()
        .unwrap();

    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    let logged = logged(err.as_bytes());
    assert_eq!(out, "", "{err}");
    assert_eq!(logged.len(), 1, "{err}");
    assert!(logged[0].1.contains("/nodes/1/with/headers/x\ny"), "{err}");
    assert_eq!(ran.status.code(), Some(1));
}
