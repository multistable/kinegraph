// SPDX-License-Identifier: Apache-2.0
//! An author's first session: the built program run over one folder, one invocation after another, as an author runs it, each step judged by its line before the next is given.
//!
//! The session begins with `init refunds`, as an author's does, in a folder that holds nothing of it: a project in Python, whose worker's program uv starts with the program's own build of the library, as law W1's case in Python gives it ([`libraries`](crate::libraries)). A step is the words that it gives, from the folder that holds `refunds`, with uv's variables, and what its line holds. The session goes on through `check`, `test`, the lock file judged, the kinds listed and shown, and a deployment made and read; its last steps are `dev` over the folder, started by `init`'s next action as it is written, a run started by the `start` of its `ready`, and that run's record read, after which `dev` is told to end. Beside the session, `kinds show` is given `--out`, and a manifest that does not fit its line. A step that asks a server asks one that the test runs in development, about the space `dev`.

use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::developing::{Developing, END, alive_id};
use crate::libraries::{Wheel, wheel, with_uv};
use crate::ran::{ended_within, ran};
use crate::running::{DEVELOPMENT, PATIENCE, Running};
use crate::shared::folder;

/// A document of the workflow `refunds`, which the tests of `dev` serve: a start, then a refund by the kind `refunds.refund@1`, which the example `refunds_worker` carries.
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

/// Returns the session's steps, in their order, with `lock_path` the lock file's path as a line carries it.
fn steps(lock_path: &str) -> [Step; 8] {
    [
        Step {
            words: &["init", "refunds"],
            asks: false,
            holds: json!({"ok": true, "command": "kinegraph init"}),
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
            holds: json!({"ok": true, "command": "kinegraph kinds lock", "result": {"path": lock_path, "count": 1, "written": false}}),
            exit: 0,
        },
        Step {
            words: &["kinds", "list", "refunds"],
            asks: false,
            holds: json!({"ok": true, "command": "kinegraph kinds list"}),
            exit: 0,
        },
        Step {
            words: &["kinds", "show", "refunds.greet@1", "refunds"],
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

/// An author's first session goes from `init` to a run's record, each step in its turn: `init`, `check`, `test`, `dev`, a run started, and its record read, with the lock file, the kinds and a deployment between.
///
/// Scenario: a server runs in development, and the library's wheel is built with the release's commands; from a folder that holds no project, `init refunds` is given, then `check refunds`, `test refunds`, `kinds lock refunds --check`, `kinds list refunds` and `kinds show refunds.greet@1 refunds`, then `releases deploy refunds` and `releases deployment 1`, each of the server about the space `dev`, each with uv told the wheel's folder and a cache of the session's own; then `init`'s second next action, `dev` of the folder, is run as it is written, its `ready`'s `start` is run as it is written, its run waited for with `runs wait` and read with `runs read`, and `dev` is sent `SIGTERM`.
///
/// Expected behavior:
/// - `init refunds` answers `ok`, `true`, and exits 0;
/// - `check refunds` answers with `documents` 1, and `test refunds` with `passed` 1, each `ok` and exiting 0;
/// - `kinds lock refunds --check` answers with the lock file's path as a line carries it, the count 1 and `written` false;
/// - `kinds list refunds` answers with one item, `refunds.greet` at `1`, an effect, `Greet someone by name.`, from the lock file, with no `next`;
/// - `kinds show refunds.greet@1 refunds` answers with the manifest that the lock file holds, and the digest that the list gave;
/// - `releases deploy refunds` answers `ok`, `true`, with the deployment numbered 1, which added `refunds`, and exits 0;
/// - `releases deployment 1` answers `ok`, `true`, untrusted, with the deployment numbered 1 and its evidence, the one scenario passed, and exits 0;
/// - `dev`'s `start` starts a run, whose record shows it completed, greeting Ada, as the event file names her; `dev` ends with `end`, well, exits 0, and no program that it started runs.
#[test]
fn an_author_s_first_session() {
    let Wheel { folder: wheels, .. } = wheel();
    let session = folder("an_author_s_first_session");
    let mut variables = with_uv();
    variables.push(("UV_FIND_LINKS".into(), wheels.into()));
    variables.push(("UV_CACHE_DIR".into(), session.join("uv-cache").into()));
    let lock_file = std::fs::canonicalize(&session)
        .unwrap()
        .join("refunds/kinds.lock.json");
    std::fs::create_dir(session.join("server")).unwrap();
    let (_running, address) = Running::ready_in(&session.join("server"), &DEVELOPMENT);
    let server = format!("http://{address}");
    let steps = steps(&cli_runtime::cut_path(&lock_file));

    let mut lines = Vec::new();
    for step in steps {
        let asked = ["--server", server.as_str(), "--space", "dev"];
        let asked = if step.asks { &asked[..] } else { &[] };
        let (line, exit) = ran(&[step.words, asked].concat(), &session, &variables);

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
        [
            "refunds.greet",
            "1",
            "effect",
            "Greet someone by name.",
            "lock"
        ]
    );
    assert_eq!(listed.get("next"), None);
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(&lock_file).unwrap()).unwrap();
    assert_eq!(
        (&shown["manifest"], &shown["digest"]),
        (&written["kinds"][0], &item["digest"])
    );
    let dev = lines[0]["next_actions"][1]["command"].as_str().unwrap();
    developed(&session, dev, &variables);
}

/// Runs `dev` from `at` by `written`, `init`'s next action as it is written, with `variables`, the program's own folder first on their `PATH`, and `KINEGRAPH_LISTEN` a port of `127.0.0.1` that the system chooses; runs its `ready`'s `start` as it is written, within [`PATIENCE`]; waits for that run with `runs wait` and reads its record with `runs read`, each within the leaf's own time; then tells `dev` to end. Holds that the run completes, greeting Ada, as the event file that `init` wrote names her, that `dev` ends well, and that no program that it started runs, by their process ids; a `dev` that a failure leaves is ended as [`Developing`] ends it.
pub(crate) fn developed(at: &Path, written: &str, variables: &[(OsString, OsString)]) {
    let program = Path::new(env!("CARGO_BIN_EXE_kinegraph")).parent().unwrap();
    let mut path = program.as_os_str().to_owned();
    for (name, value) in variables {
        if name == "PATH" {
            path.push(":");
            path.push(value);
        }
    }
    let path = path.into_string().unwrap();
    let mut told: Vec<(&str, &str)> = (variables.iter())
        .filter(|(name, _)| name != "PATH")
        .map(|(name, value)| (name.to_str().unwrap(), value.to_str().unwrap()))
        .collect();
    told.extend([("PATH", path.as_str()), ("KINEGRAPH_LISTEN", "127.0.0.1:0")]);
    let (mut developing, ready) = Developing::written(at, written, &told);
    let Some(start) = ready["start"]["command"].as_str() else {
        panic!("`ready` gives no start: {ready}");
    };
    let begun = Command::new("/bin/sh")
        .args(["-c", start])
        .env_clear()
        .env("PATH", program)
        .current_dir(at)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let begun = ended_within(begun, PATIENCE, start);
    let begun: Value = serde_json::from_slice(&begun.stdout).unwrap();
    let run = begun["result"]["run"].as_str().unwrap();
    let asked = ["--server", ready["url"].as_str().unwrap(), "--space", "dev"];
    let (waited, waited_exit) = ran(&[&["runs", "wait", run][..], &asked].concat(), at, &[]);
    let (read, read_exit) = ran(&[&["runs", "read", run][..], &asked].concat(), at, &[]);
    let programs = developing.programs();
    developing.signal("TERM");
    let (rest, errors, exit) = developing.ended();

    assert_eq!(begun["result"]["verdict"], "started", "{begun}");
    assert_eq!(
        (&waited["result"]["run"]["status"], waited_exit),
        (&json!("completed"), Some(0)),
        "{waited}"
    );
    assert_eq!(
        (
            &read["result"]["run"]["status"],
            &read["result"]["run"]["output"],
            read_exit
        ),
        (
            &json!("completed"),
            &json!({"greeting": "Hello, Ada."}),
            Some(0)
        ),
        "{read}"
    );
    assert_eq!(
        (rest.last().map(String::as_str), errors, exit),
        (Some(END), Vec::new(), Some(0)),
        "{rest:?}"
    );
    assert_ne!(programs, Vec::<String>::new());
    let running: Vec<&String> = (programs.iter()).filter(|id| alive_id(id)).collect();
    assert_eq!(running, Vec::<&String>::new(), "of {programs:?}");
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
        &[],
    );
    let (cut, cut_exit) = ran(&["kinds", "show", "shop.long@1", "shown"], &session, &[]);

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
