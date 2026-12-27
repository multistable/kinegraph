// SPDX-License-Identifier: Apache-2.0
//! What `test` says through the built program where no reason names what it meets: a scenario that holds what this build does not carry out (command line §1, §4).

use std::process::Command;

use crate::shared::folder;

/// A scenario that holds what this build does not carry out is said on one line on standard error, which names the scenario's file and the arrival by its pointer, with nothing on standard output, and the program exits 1.
///
/// Scenario: from a folder that holds a document whose run completes, and a scenario of it with one arrival, a request to stop, `test` is run.
///
/// Expected behavior:
/// - standard output is empty;
/// - standard error is one line, which names the scenario's file and `/arrivals/0`;
/// - it exits 1.
#[test]
fn a_scenario_that_holds_what_this_build_does_not_carry_out_is_said_on_standard_error() {
    let at = folder("authoring-not-carried-out");
    std::fs::write(
        at.join("d.workflow.json"),
        r#"{"kinegraph":1,"name":"d","nodes":[{"id":"start","kind":"on_start@1"},{"id":"pause","kind":"wait@1","with":{"duration_seconds":60}}],"edges":[{"from":"start","to":"pause"}]}"#,
    )
    .unwrap();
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
    assert_eq!(out, "");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.contains(&*file.to_string_lossy()), "{err}");
    assert!(err.contains("`/arrivals/0`"), "{err}");
    assert_eq!(ran.status.code(), Some(1));
}
