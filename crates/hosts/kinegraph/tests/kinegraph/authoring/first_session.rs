// SPDX-License-Identifier: Apache-2.0
//! An author's first session: the built program run over one folder, one invocation after another, as an author runs it, each step judged by its line before the next is given.
//!
//! The session begins with `init refunds`, as an author's does, in a folder that holds nothing of it: a project in Python, whose worker's program uv starts with the program's own build of the library, as law W1's case in Python gives it ([`libraries`](crate::libraries)). A step is the words that it gives, from the folder that holds `refunds`, with uv's variables, and what its line holds. The session goes on through `check`, `test`, the lock file judged, the kinds listed and shown, and a deployment made and read; its last steps are `dev` over the folder, started by `test`'s next action as it is written, a run started by the `start` of its `ready`, and that run waited for and its record read by the next actions of `runs start`, after which `dev` is told to end. A second case takes the folder that such a session left to Temporal, by the author's two edits and no other (law W8). Beside the session, `kinds lock` writes the lock file of a project that holds none, and `kinds show` is given `--out`, and a manifest that does not fit its line. A step that asks a server asks one that the test runs in development, about the space `dev`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::dev_process::{DevProcess, NAMESPACE};
use crate::developed::developed;
use crate::developing::{Developing, Workers, project};
use crate::initialized::{files, passes};
use crate::libraries::{Wheel, wheel, with_uv};
use crate::ran::ran;
use crate::running::{DEVELOPMENT, Running};
use crate::serving::on_temporal::temporal_settings;
use crate::shared::folder;
use crate::telling_the_runner::program_ended;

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
/// Scenario: a server runs in development, and the library's wheel is built with the release's commands; from a folder that holds no project, `init refunds` is given, then `check refunds`, `test refunds`, `kinds lock refunds --check`, `kinds list refunds` and `kinds show refunds.greet@1 refunds`, then `releases deploy refunds` and `releases deployment 1`, each of the server about the space `dev`, each with uv told the wheel's folder and a cache of the session's own; then `test`'s next action, `dev` of the folder, is run as it is written, its `ready`'s `start` is run as it is written, its run waited for and read by `runs start`'s two next actions, `runs wait` and `runs read`, each as it is written, and `dev` is sent `SIGTERM`.
///
/// Expected behavior:
/// - `init refunds` answers `ok`, `true`, and exits 0;
/// - `check refunds` answers with `documents` 1, and `test refunds` with `passed` 1, each `ok` and exiting 0;
/// - `test refunds` names one next action, `kinegraph dev` of the folder as the system resolves it, the words of `init`'s second;
/// - `kinds lock refunds --check` answers with the lock file's path as a line carries it, the count 1 and `written` false;
/// - `kinds list refunds` answers with one item, `refunds.greet` at `1`, an effect, `Greet someone by name.`, from the lock file, with no `next`;
/// - `kinds show refunds.greet@1 refunds` answers with the manifest that the lock file holds, and the digest that the list gave;
/// - `releases deploy refunds` answers `ok`, `true`, with the deployment numbered 1, which added `refunds`, and exits 0;
/// - `releases deployment 1` answers `ok`, `true`, untrusted, with the deployment numbered 1 and its evidence, the one scenario passed, and exits 0;
/// - `dev`'s `start` starts a run, whose next actions are `runs wait`, then `runs read`, of it, and whose record shows it completed, greeting Ada, as the event file names her; `dev` ends with `end`, well, exits 0, and no program that it started runs.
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
    let tested = lines[2]["next_actions"].as_array().unwrap();
    assert_eq!(
        tested.as_slice(),
        [lines[0]["next_actions"][1].clone()],
        "{}",
        lines[2]
    );
    let dev = tested[0]["command"].as_str().unwrap();
    developed(&session, dev, &variables);
}

/// The words of `dev` over the session's folder, from the folder above it, with the settings file that names the Temporal runner, which [`temporal_settings`] writes there.
const ON_TEMPORAL: [&str; 3] = ["refunds", "--config", "temporal.toml"];

/// What the author writes in that settings file for a store of another file, as the refusal's fix says.
const ANOTHER_STORE: &str = "[store]\ndata = \"refunds/.kinegraph/temporal.db\"\n";

/// What the fix of the refusal says of a store that the other runner has served.
const FOR_THE_OTHER_RUNNER: &str = "for `other_runner`, set `runner.kind` to the runner that has served the store, or give `store.data` another file;";

/// The last line of a program in Python that is told the Temporal runner and whose environment holds the library without its part for Temporal.
const WITHOUT_ITS_PART: &str = "kinegraph.server.NotStarted: KINEGRAPH_RUNNER_KIND is `temporal`, and Temporal's library is not installed: write `kinegraph[temporal]` in place of `kinegraph` in the file that names the project's dependencies, such as `pyproject.toml`, and install them again";

/// Returns what each file under the project's folder `refunds` holds, by its path from there, but those that a run of the project on Temporal may write: uv's lock and its environment, the file of [`ANOTHER_STORE`] with what SQLite keeps beside it, and Python's `__pycache__`, which [`files`] leaves out.
fn held(refunds: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    (files(refunds).into_iter())
        .filter(|path| {
            let text = path.to_string_lossy();
            text != "uv.lock"
                && !path.starts_with(".venv")
                && !text.starts_with(".kinegraph/temporal.db")
        })
        .map(|path| {
            let bytes = std::fs::read(refunds.join(&path)).unwrap();
            (path, bytes)
        })
        .collect()
}

/// Holds that `dev`, run from `session` by [`ON_TEMPORAL`] with `variables` alone, is refused for the store that the local runner has served, with the fix that says what its author does.
fn refused_for_its_store(session: &Path, variables: &[(&str, &str)]) {
    let words = [&ON_TEMPORAL[..], &DEVELOPMENT].concat();
    let (lines, errors, exit) = Developing::start_with(session, &words, variables).ended();

    assert_eq!((lines.len(), errors, exit), (1, Vec::new(), Some(4)));
    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    let error = &line["error"];
    assert_eq!(
        (
            &line["command"],
            &error["reason"],
            &error["code"],
            &error["details"]
        ),
        (
            &json!("kinegraph dev"),
            &json!("store_refused"),
            &json!("refused"),
            &json!({"why": "other_runner"})
        ),
        "{line}"
    );
    let fix = line["fix"].as_str().unwrap();
    assert!(fix.contains(FOR_THE_OTHER_RUNNER), "{fix}");
}

/// The folder of a first session runs on Temporal once its author has given the store another file and named the library's part for Temporal, as the refusal of `dev` and the last line of the project's program say it, and has changed nothing else of the project (law W8).
///
/// Scenario: the library's wheel is built with the release's commands; `init refunds` is run in a folder of the case's own, then what a case of law W1 runs over the project, and `dev` and a run of it as the first session runs them, with uv told the wheel's folder and a cache of the case's own, so that uv's environment and `dev`'s store under the local runner stand in the project's folder. Then, over Temporal's development server, `dev` is started with a settings file that names the Temporal runner, its address and its Temporal namespace, and no variable of the runner's; again, once that file gives `store.data` another file under the project's folder; and, once `pyproject.toml` requires `kinegraph[temporal]` in place of `kinegraph` and what a case of law W1 runs has been run again, once more, with a run of the project as before. uv installs what the edit adds as the first of those programs starts, before any `dev` waits for it. Last, `dev` is started with no setting, and asked for the run of the first session. The case needs what the case of law W1 for Python needs, and Temporal's library from where uv takes the library's own dependencies.
///
/// Expected behavior:
/// - the first `dev` on Temporal is refused, before it writes an event, as `store_refused` with `other_runner`, `refused`, and exits 4; the fix says to give `store.data` another file, or to set `runner.kind` back;
/// - under the second, the program ends with status 1, and its last line, on `err`, names the word to write and the file to write it in;
/// - before the edit of `pyproject.toml` and after it, the program gives the lock file that `init` wrote, `check` refuses nothing, `test` passes and `kinds lock --check` passes;
/// - under the third, the run that `dev`'s `start` starts completes, greeting Ada, with one attempt at `greet`, ended with no failure; `dev`, told to end, ends well, and no program that it started runs;
/// - of the files that the first session left in the project's folder, and of any beside them, `pyproject.toml` alone has changed, and holds that edit: all but uv's lock and environment, the store's new file with what SQLite keeps beside it, and Python's `__pycache__`;
/// - `dev` with no setting starts on the store that the first session left, and reads that session's run from it.
#[test]
fn the_folder_of_a_first_session_runs_on_temporal_with_its_library_s_part_named() {
    let Wheel { folder: wheels, .. } = wheel();
    let session = folder("tfoafsrotwilpn");
    let mut variables = with_uv();
    variables.push(("UV_FIND_LINKS".into(), wheels.into()));
    variables.push(("UV_CACHE_DIR".into(), session.join("uv-cache").into()));
    let told: Vec<(&str, &str)> = (variables.iter())
        .map(|(name, value)| (name.to_str().unwrap(), value.to_str().unwrap()))
        .collect();
    let (initialized, _exit) = ran(&["init", "refunds"], &session, &variables);
    let (refunds, dev) = passes(&session, "refunds", &variables, &initialized);
    let first = developed(&session, &dev, &variables);
    let mut wanted = held(&refunds);

    let temporal = DevProcess::listening();
    temporal_settings(&session, "", &temporal.address(), NAMESPACE);
    refused_for_its_store(&session, &told);

    temporal_settings(&session, ANOTHER_STORE, &temporal.address(), NAMESPACE);
    let words = [&ON_TEMPORAL[..], &DEVELOPMENT].concat();
    let (said, ended) = program_ended(&session, &words, &told);
    assert_eq!(
        [said, ended],
        [
            json!({"event": "said", "untrusted": true, "worker": 1, "stream": "err", "text": WITHOUT_ITS_PART}),
            json!({"event": "worker", "untrusted": true, "worker": 1, "status": 1}),
        ]
    );

    let build = refunds.join("pyproject.toml");
    let text = std::fs::read_to_string(&build).unwrap();
    let (before, after) = text.split_once("\"kinegraph==").unwrap();
    let edited = format!("{before}\"kinegraph[temporal]=={after}");
    std::fs::write(&build, &edited).unwrap();
    wanted.insert("pyproject.toml".into(), edited.into_bytes());
    passes(&session, "refunds", &variables, &initialized);
    let written = format!("kinegraph dev {}", ON_TEMPORAL.join(" "));
    let read = developed(&session, &written, &variables);

    let greet = (read["result"]["firings"].as_array().unwrap().iter())
        .find(|firing| firing["node"] == "greet")
        .unwrap();
    let attempts: Vec<(&Value, bool, &Value)> = (greet["attempts"].as_array().unwrap().iter())
        .map(|attempt| {
            let ended = attempt["ended_at"].is_string();
            (&attempt["attempt"], ended, &attempt["failure"])
        })
        .collect();
    assert_eq!(attempts, [(&json!(1), true, &Value::Null)], "{read}");
    let left = held(&refunds);
    let changed: BTreeSet<&PathBuf> = (wanted.keys().chain(left.keys()))
        .filter(|path| wanted.get(*path) != left.get(*path))
        .collect();
    assert_eq!(changed, BTreeSet::new());

    let (_developing, ready) = Developing::ready_with(&refunds, &told);
    let run = first["result"]["run"]["run"].as_str().unwrap();
    let url = ready["url"].as_str().unwrap();
    let asked = ["runs", "read", run, "--server", url, "--space", "dev"];
    let (kept, exit) = ran(&asked, &session, &[]);
    assert_eq!((&kept["result"], exit), (&first["result"], Some(0)));
}

/// `kinds lock`, through the program, writes the lock file of a project that holds none, and the lock file that it wrote then passes its check.
///
/// Scenario: a project `refunds` holds no lock file, and its one worker's program is the example `refunds_worker`; from the folder above it, `kinds lock refunds` is given, then `kinds lock refunds --check`.
///
/// Expected behavior:
/// - the first answers `ok`, with the lock file's path as a line carries it, the count 1 and `written` true, and exits 0, and the file stands;
/// - the second answers `ok`, with the same path, the count 1 and `written` false, and exits 0.
#[test]
fn kinds_lock_writes_the_lock_file_of_a_project_that_holds_none() {
    let refunds = project("kinds_lock_writes", Workers::Refunds);
    let session = refunds.parent().unwrap();
    let lock_file = refunds.join("kinds.lock.json");
    assert!(!lock_file.exists());

    let (written, written_exit) = ran(&["kinds", "lock", "refunds"], session, &[]);
    let (checked, checked_exit) = ran(&["kinds", "lock", "refunds", "--check"], session, &[]);

    let path = cli_runtime::cut_path(&lock_file);
    assert_eq!(
        (&written["ok"], &written["result"], written_exit),
        (
            &json!(true),
            &json!({"path": path, "count": 1, "written": true}),
            Some(0)
        ),
        "{written}"
    );
    assert!(lock_file.is_file());
    assert_eq!(
        (&checked["ok"], &checked["result"], checked_exit),
        (
            &json!(true),
            &json!({"path": path, "count": 1, "written": false}),
            Some(0)
        ),
        "{checked}"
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
