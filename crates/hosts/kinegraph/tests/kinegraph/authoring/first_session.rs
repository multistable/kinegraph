// SPDX-License-Identifier: Apache-2.0
//! An author's first session: the built program run over one folder, one invocation after another, as an author runs it, each step judged by its line before the next is given.
//!
//! The folder `refunds` holds what the session's steps read: a project file that names one worker's program, the example `refunds_worker`, by its path, which carries the project's one kind of its own, `refunds.refund@1`; a document of the workflow `refunds`, which names that kind; and a scenario of the document. The session writes the lock file that holds the kind's manifest. A step is the words that it gives, from the folder that holds `refunds`, and what its line holds.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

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
    /// What the line holds beside `format_version`, `args` and `next_actions`: `ok`, `command`, and `result` or `error`.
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

/// Returns the path of the example `refunds_worker`, which `cargo test` builds in the folder of the build's profile, among the folders that hold this test's binary.
fn worker() -> PathBuf {
    let binary = std::env::current_exe().unwrap();
    let name = format!("refunds_worker{}", std::env::consts::EXE_SUFFIX);
    let built = (binary.ancestors().skip(1))
        .map(|folder| folder.join("examples").join(&name))
        .find(|built| built.is_file());
    built.unwrap_or_else(|| {
        panic!(
            "the example worker is in no folder above {}: `cargo test -p kinegraph` builds it, and a run narrowed to `--test kinegraph` does not",
            binary.display()
        )
    })
}

/// An author's first session goes from the folder `refunds` to what each step answers, each step in its turn.
///
/// Scenario: a folder holds the folder `refunds`, with its project file, its document and its scenario; from the first folder, `kinds lock refunds` is given, then `check refunds`, `test refunds`, `kinds lock refunds --check`, `kinds list refunds` and `kinds show refunds.refund@1 refunds`.
///
/// Expected behavior:
/// - `kinds lock refunds` answers `ok`, `true`, with the lock file's path, the count 1 and `written` true, and exits 0;
/// - `check refunds` answers with `documents` 1, and `test refunds` with `passed` 1, each `ok` and exiting 0;
/// - `kinds lock refunds --check` answers with the count 1 and `written` false;
/// - `kinds list refunds` answers with one item, `refunds.refund` at `1`, an effect, `Refund an order.`, from the lock file, with no `next`;
/// - `kinds show refunds.refund@1 refunds` answers with the manifest that the lock file holds, and the digest that the list gave.
#[test]
fn an_author_s_first_session() {
    let session = folder("an_author_s_first_session");
    let refunds = session.join("refunds");
    std::fs::create_dir(&refunds).unwrap();
    let project = format!(
        "project = 1\n\n[[workers]]\ncommand = [{}]\n",
        serde_json::to_string(&worker()).unwrap()
    );
    std::fs::write(refunds.join("kinegraph.toml"), project).unwrap();
    std::fs::write(refunds.join("refunds.workflow.json"), DOCUMENT).unwrap();
    std::fs::write(refunds.join("refunds.scenario.json"), SCENARIO).unwrap();
    let lock_file = std::fs::canonicalize(&refunds)
        .unwrap()
        .join("kinds.lock.json");
    let locked = |written: bool| json!({"path": lock_file.to_string_lossy(), "count": 1, "written": written});
    let steps = [
        Step {
            words: &["kinds", "lock", "refunds"],
            holds: json!({"ok": true, "command": "kinegraph kinds lock", "result": locked(true)}),
            exit: 0,
        },
        Step {
            words: &["check", "refunds"],
            holds: json!({"ok": true, "command": "kinegraph check", "result": {"documents": 1}}),
            exit: 0,
        },
        Step {
            words: &["test", "refunds"],
            holds: json!({"ok": true, "command": "kinegraph test", "result": {"passed": 1}}),
            exit: 0,
        },
        Step {
            words: &["kinds", "lock", "refunds", "--check"],
            holds: json!({"ok": true, "command": "kinegraph kinds lock", "result": locked(false)}),
            exit: 0,
        },
        Step {
            words: &["kinds", "list", "refunds"],
            holds: json!({"ok": true, "command": "kinegraph kinds list"}),
            exit: 0,
        },
        Step {
            words: &["kinds", "show", "refunds.refund@1", "refunds"],
            holds: json!({"ok": true, "command": "kinegraph kinds show"}),
            exit: 0,
        },
    ];

    let mut lines = Vec::new();
    for step in steps {
        let (line, exit) = ran(step.words, &session);

        let holds = (step.holds.as_object().unwrap().keys())
            .map(|key| (key.clone(), line[key].clone()))
            .collect();
        assert_eq!(Value::Object(holds), step.holds, "{:?}: {line}", step.words);
        assert_eq!(exit, Some(step.exit), "{:?}", step.words);
        lines.push(line);
    }
    let (listed, shown) = (&lines[4]["result"], &lines[5]["result"]);
    let item = &listed["kinds"][0];
    assert_eq!(listed["kinds"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        [
            &item["kind"],
            &item["version"],
            &item["shape"],
            &item["description"],
            &item["from"]
        ],
        ["refunds.refund", "1", "effect", "Refund an order.", "lock"]
    );
    assert_eq!(listed.get("next"), None);
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(&lock_file).unwrap()).unwrap();
    assert_eq!(
        (&shown["manifest"], &shown["digest"]),
        (&written["kinds"][0], &item["digest"])
    );
}
