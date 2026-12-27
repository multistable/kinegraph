// SPDX-License-Identifier: Apache-2.0
//! The words of `check` and `test`, judged through the built program as its words are read: a path, by its form, by the rule that the two share (command line §8).

use std::process::Command;

use serde_json::{Value, json};

use crate::shared::folder;

/// An empty path is refused as `invalid_argument` of `path` as its word is read, before any file is read, wherever it stands among the paths.
///
/// Scenario: from a folder that holds one document that the check refuses nothing in, and one scenario of it, `check ""` is run, then `check a.workflow.json ""`, then `test ""` and `test a.scenario.json ""`.
///
/// Expected behavior:
/// - each writes one line and nothing on standard error, and is refused as `invalid_argument` of `path`, whose `expected` says a path that is not empty, exiting 2.
#[test]
fn an_empty_path_is_refused_as_its_word_is_read() {
    let at = folder("authoring-empty-path");
    std::fs::write(
        at.join("a.workflow.json"),
        r#"{"kinegraph":1,"name":"a","nodes":[{"id":"start","kind":"on_start@1"}],"edges":[]}"#,
    )
    .unwrap();
    std::fs::write(
        at.join("a.scenario.json"),
        r#"{"scenario":1,"name":"a","document":"a.workflow.json"}"#,
    )
    .unwrap();

    for words in [
        &["check", ""][..],
        &["check", "a.workflow.json", ""][..],
        &["test", ""][..],
        &["test", "a.scenario.json", ""][..],
    ] {
        let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
            .args(words)
            .env_clear()
            .current_dir(&at)
            .output()
            .unwrap();

        let (out, err) = (
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr),
        );
        assert_eq!(
            (out.lines().count(), err.as_ref()),
            (1, ""),
            "{words:?}: {out}"
        );
        let line: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            (
                &line["error"]["reason"],
                &line["error"]["details"],
                ran.status.code()
            ),
            (
                &json!("invalid_argument"),
                &json!({"argument": "path", "expected": "a path that is not empty"}),
                Some(2)
            ),
            "{words:?}"
        );
    }
}
