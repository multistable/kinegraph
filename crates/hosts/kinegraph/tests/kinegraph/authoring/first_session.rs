// SPDX-License-Identifier: Apache-2.0
//! An author's first session: the built program run over one folder, one invocation after another, as an author runs it, each step judged by its line before the next is given.
//!
//! The folder `refunds` holds what the session's steps read: a document of the workflow `refunds`, which names one kind of its own, `refunds.refund@1`, the lock file that holds that kind's manifest, and a scenario of the document. A step is the words that it gives, from the folder that holds `refunds`, and what its line holds; a step that asks a server asks one that the test runs in development, about the space `dev`.

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use crate::running::{DEVELOPMENT, Running};
use crate::shared::folder;

/// The folder's document: a start, then a refund by the kind `refunds.refund@1`.
const DOCUMENT: &str = r#"{
  "kinegraph": 1,
  "name": "refunds",
  "description": "Refund an order.",
  "input_schema": {
    "type": "object",
    "properties": {"order_id": {"type": "string"}},
    "required": ["order_id"]
  },
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "refund", "kind": "refunds.refund@1", "with": {"order_id": {"$expr": "input.order_id"}}}
  ],
  "edges": [{"from": "start", "to": "refund"}],
  "output": {"refund_id": {"$expr": "steps.refund.output.refund_id"}}
}
"#;

/// The folder's lock file: the manifest of `refunds.refund@1`.
const LOCK_FILE: &str = r#"{"lock":1,"kinds":[{"manifest":1,"kind":"refunds.refund","version":"1","shape":"effect","description":"Refund an order.","config":{"type":"object","properties":{"order_id":{"type":"string","description":"The order to refund.","x-takes":"expression"}},"required":["order_id"],"additionalProperties":false,"description":"What a refund takes."},"ports":{"main":{"schema":{"type":"object","properties":{"refund_id":{"type":"string","description":"The refund's id."}},"required":["refund_id"],"description":"What a refund gives."}}},"failures":{},"examples":[{"with":{"order_id":"o1"},"port":"main","output":{"refund_id":"r1"}}]}]}
"#;

/// The folder's scenario: an order refunded, its refund answered by the kind's first example.
const SCENARIO: &str = r#"{
  "scenario": 1,
  "name": "an order is refunded",
  "document": "refunds.workflow.json",
  "event": {"order_id": "o1"},
  "expect": {
    "status": "completed",
    "tokens": [{"node": "refund", "port": "main", "holds": {"/refund_id": "r1"}}]
  }
}
"#;

/// One step of the session: the words that it gives, and what its line holds.
struct Step {
    /// The words after the program's name.
    words: &'static [&'static str],
    /// Whether the step asks the session's server, with `--server` and `--space dev` after its words.
    asks: bool,
    /// What the line holds beside `format_version`, `args` and `next_actions`: `ok`, `command`, and `result` or `error`, or, under a key that opens with `/`, what the line holds at that pointer.
    holds: Value,
    /// The exit.
    exit: i32,
}

/// Returns the line that the program prints for `words`, run from `at` with no variable, and its exit, where it wrote one line and nothing on standard error.
fn ran(words: &[&str], at: &Path) -> (Value, Option<i32>) {
    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .current_dir(at)
        .env_clear()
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
    (serde_json::from_str(&out).unwrap(), ran.status.code())
}

/// An author's first session goes from the folder `refunds` to what each step answers, each step in its turn.
///
/// Scenario: a folder holds the folder `refunds`, with its document, its lock file and its scenario, and a server runs in development; from the first folder, `check refunds` is given, then `test refunds`, then `releases deploy refunds` and `releases deployment 1`, each of the server about the space `dev`.
///
/// Expected behavior:
/// - `check refunds` answers `ok`, `true`, of `kinegraph check`, with `documents` 1, the one document that the folder holds, and exits 0;
/// - `test refunds` answers `ok`, `true`, of `kinegraph test`, with `passed` 1, the one scenario that the folder holds, and exits 0;
/// - `releases deploy refunds` answers `ok`, `true`, with the deployment numbered 1, which added `refunds`, and exits 0;
/// - `releases deployment 1` answers `ok`, `true`, untrusted, with the deployment numbered 1 and its evidence, the one scenario passed, and exits 0.
#[test]
fn an_author_s_first_session() {
    let session = folder("an_author_s_first_session");
    let refunds = session.join("refunds");
    std::fs::create_dir(&refunds).unwrap();
    std::fs::write(refunds.join("refunds.workflow.json"), DOCUMENT).unwrap();
    std::fs::write(refunds.join("kinds.lock.json"), LOCK_FILE).unwrap();
    std::fs::write(refunds.join("refunds.scenario.json"), SCENARIO).unwrap();
    std::fs::create_dir(session.join("server")).unwrap();
    let (_running, address) = Running::ready_in(&session.join("server"), &DEVELOPMENT);
    let server = format!("http://{address}");
    let steps = [
        Step {
            words: &["check", "refunds"],
            asks: false,
            holds: json!({"ok": true, "command": "kinegraph check", "result": {"documents": 1}}),
            exit: 0,
        },
        Step {
            words: &["test", "refunds"],
            asks: false,
            holds: json!({"ok": true, "command": "kinegraph test", "result": {"passed": 1}}),
            exit: 0,
        },
        Step {
            words: &["releases", "deploy", "refunds"],
            asks: true,
            holds: json!({"ok": true, "command": "kinegraph releases deploy", "/result/number": 1, "/result/changes/0/change": "added", "/result/changes/0/workflow": "refunds"}),
            exit: 0,
        },
        Step {
            words: &["releases", "deployment", "1"],
            asks: true,
            holds: json!({"ok": true, "command": "kinegraph releases deployment", "untrusted": true, "/result/number": 1, "/result/evidence": {"passed": 1}}),
            exit: 0,
        },
    ];

    for step in steps {
        let asked = ["--server", server.as_str(), "--space", "dev"];
        let asked = if step.asks { &asked[..] } else { &[] };
        let (line, exit) = ran(&[step.words, asked].concat(), &session);

        let holds = (step.holds.as_object().unwrap().keys())
            .map(|key| {
                let held = if key.starts_with('/') {
                    line.pointer(key)
                } else {
                    line.get(key)
                };
                (key.clone(), held.cloned().unwrap_or_default())
            })
            .collect();
        assert_eq!(Value::Object(holds), step.holds, "{:?}: {line}", step.words);
        assert_eq!(exit, Some(step.exit), "{:?}", step.words);
    }
}
