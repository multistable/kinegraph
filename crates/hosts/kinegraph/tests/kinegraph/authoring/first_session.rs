// SPDX-License-Identifier: Apache-2.0
//! An author's first session: the built program run over one folder, one invocation after another, as an author runs it, each step judged by its line before the next is given.
//!
//! The folder `refunds` holds what the session's steps read: a project file that names one worker's program, the example `refunds_worker`, by its path, which carries the project's one kind of its own, `refunds.refund@1`; a document of the workflow `refunds`, which names that kind; and a scenario of the document. The session writes the lock file that holds the kind's manifest. A step is the words that it gives, from the folder that holds `refunds`, and what its line holds. The session's last step is `dev` over the folder, with an event file of the order `o1`: the run that its `ready`'s `start` starts, as it is written, is waited for, and `dev` is told to end. Beside the session, `kinds show` is given `--out`, and a manifest that does not fit its line. A step that asks a server asks one that the test runs in development, about the space `dev`.

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use crate::built::example;
use crate::developing::{Developing, END};
use crate::running::{DEVELOPMENT, Running};
use crate::shared::folder;

/// The folder's document: a start, then a refund by the kind `refunds.refund@1`.
pub(crate) const DOCUMENT: &str = r#"{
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

/// Returns the session's steps, in their order, with `lock_path` the lock file's path as a line carries it.
fn steps(lock_path: &str) -> [Step; 8] {
    let locked = |written: bool| json!({"path": lock_path, "count": 1, "written": written});
    [
        Step {
            words: &["kinds", "lock", "refunds"],
            asks: false,
            holds: json!({"ok": true, "command": "kinegraph kinds lock", "result": locked(true)}),
            exit: 0,
        },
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
            words: &["kinds", "lock", "refunds", "--check"],
            asks: false,
            holds: json!({"ok": true, "command": "kinegraph kinds lock", "result": locked(false)}),
            exit: 0,
        },
        Step {
            words: &["kinds", "list", "refunds"],
            asks: false,
            holds: json!({"ok": true, "command": "kinegraph kinds list"}),
            exit: 0,
        },
        Step {
            words: &["kinds", "show", "refunds.refund@1", "refunds"],
            asks: false,
            holds: json!({"ok": true, "command": "kinegraph kinds show"}),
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
    ]
}

/// An author's first session goes from the folder `refunds` to what each step answers, each step in its turn.
///
/// Scenario: a folder holds the folder `refunds`, with its project file, its document and its scenario, and a server runs in development; from the first folder, `kinds lock refunds` is given, then `check refunds`, `test refunds`, `kinds lock refunds --check`, `kinds list refunds` and `kinds show refunds.refund@1 refunds`, then `releases deploy refunds` and `releases deployment 1`, each of the server about the space `dev`; then the folder is given an event file of the order `o1`, and `dev refunds` is run on a port of `127.0.0.1` that the system chooses; its `ready`'s `start` is run as it is written, its run waited for with `runs wait`, and `dev` is sent `SIGTERM`.
///
/// Expected behavior:
/// - `kinds lock refunds` answers `ok`, `true`, with the lock file's path as a line carries it, the count 1 and `written` true, and exits 0;
/// - `check refunds` answers with `documents` 1, and `test refunds` with `passed` 1, each `ok` and exiting 0;
/// - `kinds lock refunds --check` answers with the count 1 and `written` false;
/// - `kinds list refunds` answers with one item, `refunds.refund` at `1`, an effect, `Refund an order.`, from the lock file, with no `next`;
/// - `kinds show refunds.refund@1 refunds` answers with the manifest that the lock file holds, and the digest that the list gave;
/// - `releases deploy refunds` answers `ok`, `true`, with the deployment numbered 1, which added `refunds`, and exits 0;
/// - `releases deployment 1` answers `ok`, `true`, untrusted, with the deployment numbered 1 and its evidence, the one scenario passed, and exits 0;
/// - `dev`'s `start` starts a run, which completes with the refund `o1-…` that `refunds_worker` gives, and `dev` ends with `end`, well, and exits 0.
#[test]
fn an_author_s_first_session() {
    let session = folder("an_author_s_first_session");
    let refunds = session.join("refunds");
    std::fs::create_dir(&refunds).unwrap();
    let project = format!(
        "project = 1\n\n[[workers]]\ncommand = [{}]\n",
        serde_json::to_string(&example("refunds_worker", "kinegraph")).unwrap()
    );
    std::fs::write(refunds.join("kinegraph.toml"), project).unwrap();
    std::fs::write(refunds.join("refunds.workflow.json"), DOCUMENT).unwrap();
    std::fs::write(refunds.join("refunds.scenario.json"), SCENARIO).unwrap();
    let lock_file = std::fs::canonicalize(&refunds)
        .unwrap()
        .join("kinds.lock.json");
    std::fs::create_dir(session.join("server")).unwrap();
    let (_running, address) = Running::ready_in(&session.join("server"), &DEVELOPMENT);
    let server = format!("http://{address}");
    let steps = steps(&cli_runtime::cut_path(&lock_file));

    let mut lines = Vec::new();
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
    developed(&refunds, &session);
}

/// Runs the session's last step, `dev` over `refunds`, from `session`: the run that its `start` starts, as it is written, completes, and `dev` ends well once it is told to.
fn developed(refunds: &Path, session: &Path) {
    std::fs::write(refunds.join("event.json"), r#"{"order_id": "o1"}"#).unwrap();
    let (mut developing, ready) = Developing::ready(refunds);
    let start = ready["start"]["command"].as_str().unwrap();
    let program = Path::new(env!("CARGO_BIN_EXE_kinegraph")).parent().unwrap();
    let begun = Command::new("/bin/sh")
        .args(["-c", start])
        .env_clear()
        .env("PATH", program)
        .current_dir(session)
        .output()
        .unwrap();
    let begun: Value = serde_json::from_slice(&begun.stdout).unwrap();
    let run = begun["result"]["run"].as_str().unwrap();
    let url = ready["url"].as_str().unwrap();
    let (waited, waited_exit) = ran(
        &["runs", "wait", run, "--server", url, "--space", "dev"],
        session,
    );
    developing.signal("TERM");
    let (rest, errors, exit) = developing.ended();

    let refund = waited
        .pointer("/result/run/output/refund_id")
        .and_then(Value::as_str);
    assert_eq!(begun["result"]["verdict"], "started", "{begun}");
    assert_eq!(
        (&waited["result"]["run"]["status"], waited_exit),
        (&json!("completed"), Some(0)),
        "{waited}"
    );
    assert!(
        refund.is_some_and(|refund| refund.starts_with("o1-")),
        "{waited}"
    );
    assert_eq!(
        (rest, errors.as_str(), exit),
        (vec![END.to_owned()], "", Some(0))
    );
}

/// Returns the manifest of the effect `kind` at version 1, which says `description`, as a lock file lists it.
fn effect(kind: &str, description: &str) -> String {
    format!(
        r#"{{"manifest":1,"kind":"{kind}","version":"1","shape":"effect","description":"{description}","config":{{"type":"object","additionalProperties":false}},"ports":{{"main":{{"schema":{{"type":"object"}}}}}}}}"#
    )
}

/// `kinds show`, through the program, writes its result whole to the file of `--out`, as one JSON value, and its line holds the file in place of the result; a manifest that does not fit the line gives its digest and where it comes from alone, with `result_cut`.
///
/// Scenario: a folder `shown` holds a lock file of `shop.short@1` and of `shop.long@1`, whose description is 20,000 characters; from the folder above it, `kinds show shop.short@1 shown --out shown.json` is given, then `kinds show shop.long@1 shown`.
///
/// Expected behavior:
/// - the first exits 0, and its result holds `out`, the file as the system resolves it, `bytes`, the file's size, and `sha256`, a digest, and nothing else; the file holds one JSON value, the manifest whole, its `digest` and `from` `lock`;
/// - the second exits 0, with `result_cut` `true`, and its result holds `digest` and `from` `lock` alone.
#[test]
fn kinds_show_writes_its_out_file_and_cuts_a_manifest_that_does_not_fit() {
    let session = folder("kinds_show_out_and_cut");
    let shown = session.join("shown");
    std::fs::create_dir(&shown).unwrap();
    let short = effect("shop.short", "Short.");
    let long = effect("shop.long", &"d".repeat(20_000));
    std::fs::write(
        shown.join("kinds.lock.json"),
        format!("{{\"lock\":1,\"kinds\":[{long},{short}]}}\n"),
    )
    .unwrap();

    let (out, out_exit) = ran(
        &[
            "kinds",
            "show",
            "shop.short@1",
            "shown",
            "--out",
            "shown.json",
        ],
        &session,
    );
    let (cut, cut_exit) = ran(&["kinds", "show", "shop.long@1", "shown"], &session);

    let file = std::fs::canonicalize(&session).unwrap().join("shown.json");
    let bytes = std::fs::read(&file).unwrap();
    let result = out["result"].as_object().unwrap();
    assert_eq!(out_exit, Some(0));
    assert_eq!(
        (&result["out"], &result["bytes"], result.len()),
        (&json!(file.to_string_lossy()), &json!(bytes.len()), 3)
    );
    let sha256 = result["sha256"].as_str().unwrap();
    assert!(
        sha256.starts_with("sha256:") && sha256.len() == 71,
        "{sha256}"
    );
    let whole: Value = serde_json::from_slice(&bytes).unwrap();
    let manifest: Value = serde_json::from_str(&short).unwrap();
    assert_eq!(
        (
            &whole["manifest"],
            &whole["from"],
            whole["digest"].is_string()
        ),
        (&manifest, &json!("lock"), true)
    );
    assert_eq!((cut_exit, &cut["result_cut"]), (Some(0), &json!(true)));
    let result = cut["result"].as_object().unwrap();
    assert_eq!(
        (result.len(), &result["from"], result["digest"].is_string()),
        (2, &json!("lock"), true)
    );
}
