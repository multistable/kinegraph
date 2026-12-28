// SPDX-License-Identifier: Apache-2.0
//! `kinegraph dev` after a change under the project's folder: what is live after each deployment (law W3), what a refused change leaves (law W4), what it answers no change to, and the events that it writes on its own: a line cut to its bound, and `heartbeat`.
//!
//! The projects are those of `developing.rs`. Where a test shows that `dev` answered a change with the check and the deployment alone, it makes the changes that are to count for nothing together with one of a document, and reads every event up to `end`: one pass of all four would write `reloaded`, which a pass of the two never does.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};

use crate::developing::{DOCUMENT, Developing, END, Workers, alive, placed, project};
use crate::kept_texts::named;
use crate::making_the_lock::holding;
use crate::ran::add_worker;
use crate::running::{PATIENCE, within};

/// Returns the names of `events`, in their order.
fn names(events: &[Value]) -> Vec<&str> {
    events
        .iter()
        .map(|event| event["event"].as_str().unwrap())
        .collect()
}

/// Writes the file at `path` again with what it holds, over its own bytes and in place: the file keeps its inode and its length and is never half written, so that its write time alone tells `dev` of the change. [`placed`] would move a new file in.
fn rewritten(path: &Path) {
    let text = std::fs::read(path).unwrap();
    let mut file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    std::io::Write::write_all(&mut file, &text).unwrap();
}

/// How many `heartbeat`s the wait for a deployment of 200 documents passes by, a minute in which `dev` writes nothing: such a deployment may take longer than one `heartbeat`.
const DEPLOYING: usize = 4;

/// The document of the workflow `second`, which [`noting`] gives the kind of: a start, then a note by the kind `refunds.note@1`.
const SECOND: &str = r#"{
  "kinegraph": 1,
  "name": "second",
  "description": "Note an order.",
  "nodes": [{"id": "start", "kind": "on_start@1"}, {"id": "note", "kind": "refunds.note@1"}],
  "edges": [{"from": "start", "to": "note"}]
}
"#;

/// The shell script of a worker's program that gives the manifest of `refunds.note@1`, described as `Note an order twice.` where the folder holds `twice.flag` and as `Note an order.` otherwise, and that otherwise waits as long as a test.
const NOTING: &str = r#"for word in "$@"; do last=$word; done
if [ "$last" = --manifests ]; then
  described='Note an order.'
  if [ -e twice.flag ]; then described='Note an order twice.'; fi
  printf '{"lock":1,"kinds":[{"manifest":1,"kind":"refunds.note","version":"1","shape":"effect","description":"%s","config":{"type":"object","additionalProperties":false},"ports":{"main":{"schema":{"type":"object"}}}}]}\n' "$described"
  exit 0
fi
exec /bin/sleep 600
"#;

/// Adds [`NOTING`] to the project file of the folder `refunds`, as the program of a worker after its others.
fn noting(refunds: &Path) {
    let script = refunds.parent().unwrap().join("noting.sh");
    std::fs::write(&script, NOTING).unwrap();
    add_worker(refunds, &json!(["/bin/sh", script]));
}

/// Returns the line of `kinegraph` run with `words`, then the words that ask the server at `url` about the space `dev`, with no variable, from the folder `at`.
fn asked(url: &str, at: &Path, words: &[&str]) -> Value {
    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .args(["--server", url, "--space", "dev"])
        .env_clear()
        .current_dir(at)
        .output()
        .unwrap();
    serde_json::from_slice(&ran.stdout).unwrap()
}

/// Returns the line of `runs start <workflow>` of the server at `url`, in the space `dev`, of an order `o1`, whose event file stands in `session`.
fn started(url: &str, workflow: &str, session: &Path) -> Value {
    std::fs::write(session.join("order.json"), r#"{"order_id": "o1"}"#).unwrap();
    asked(
        url,
        session,
        &["runs", "start", workflow, "--event", "@order.json"],
    )
}

/// Returns the digest of the revision of the document at `path` beside the manifests that the lock file of its folder holds of the kinds that it names, as deployments §1 forms it, worked out apart from the program.
fn revision_of(path: &Path) -> String {
    let read = |path: &Path| -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let (document, lock) = (read(path), read(&path.with_file_name("kinds.lock.json")));
    let names: Vec<&Value> = (document["nodes"].as_array().unwrap().iter())
        .map(|node| &node["kind"])
        .collect();
    let manifests: Vec<Value> = (lock["kinds"].as_array().unwrap().iter())
        .filter(|manifest| {
            let text = |member: &str| manifest[member].as_str().unwrap().to_owned();
            names.contains(&&json!(format!("{}@{}", text("kind"), text("version"))))
        })
        .cloned()
        .collect();
    named(&document, &manifests).as_str().to_owned()
}

/// Returns what is live in the space `dev` of the server at `url`, as the leaves read it beside the folder `refunds`: of each of its documents, in the order of their files' names, its workflow, the revision that a run of it starts from, as `runs read` gives it, and the revision of the document; and the changes of `releases plan` of the folder, pruning, which are none where the space holds those revisions live, and no other workflow.
fn live(url: &str, refunds: &Path) -> (Vec<(String, Value, String)>, Value) {
    let session = refunds.parent().unwrap();
    let mut documents: Vec<_> = (std::fs::read_dir(refunds).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.to_string_lossy().ends_with(".workflow.json"))
        .collect();
    documents.sort();
    let revisions = (documents.iter())
        .map(|path| {
            let document: Value =
                serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
            let workflow = document["name"].as_str().unwrap().to_owned();
            let run = started(url, &workflow, session)["result"]["run"].clone();
            let read = asked(url, session, &["runs", "read", run.as_str().unwrap()]);
            (
                workflow,
                read["result"]["run"]["revision"].clone(),
                revision_of(path),
            )
        })
        .collect();
    let folder = refunds.to_str().unwrap();
    let planned = asked(url, session, &["releases", "plan", folder, "--prune"]);
    (revisions, planned["result"]["changes"].clone())
}

/// Returns the changes of `deployed`, each as its workflow and what changed of it.
fn changes(deployed: &Value) -> Vec<(String, String)> {
    (deployed["changes"].as_array().unwrap().iter())
        .map(|change| {
            let text = |member: &str| change[member].as_str().unwrap().to_owned();
            (text("workflow"), text("change"))
        })
        .collect()
}

/// After each deployment that `dev` makes, the workflows that are live in the space `dev` are those of the folder's documents, each at the revision of its document and its manifests (law W3).
///
/// Scenario: once `dev` is ready over `refunds`, with a worker's program that gives the manifest of `refunds.note@1`, a document of the workflow `second`, which names that kind, is added to the folder; then its description is changed; then `twice.flag` is added, so that the program gives the manifest with another description, and the document stays as it is; then the document is removed. After each deployment, a run of each workflow of the folder is started and read, and `releases plan` of the folder, pruning, is asked for.
///
/// Expected behavior:
/// - the deployments change `second` alone: `added`, `changed`, `changed` and `retired`, in that order;
/// - the third differs in the kind `refunds.note@1` alone, and in no node or field;
/// - after each, each run of a workflow of the folder starts from the revision of its document beside the folder's lock file, and the change of that workflow names the same revision, where there is one;
/// - after each, the plan of the folder, pruning, holds no change: no other workflow is live;
/// - after the removal, a run of `second` is refused as `start_refused`, at the step `workflow`;
/// - told to end, `dev` writes `end`, and no other event but `heartbeat`, and exits 0.
#[test]
fn what_is_live_is_what_the_folder_states() {
    let refunds = project("changing-live", Workers::Refunds);
    noting(&refunds);
    let session = refunds.parent().unwrap().to_owned();
    let second = refunds.join("second.workflow.json");
    let twice = SECOND.replace("Note an order.", "Note an order twice.");

    let (developing, ready) = Developing::ready(&refunds);
    let url = ready["url"].as_str().unwrap().to_owned();
    let steps: [&dyn Fn(); 4] = [
        &|| placed(&second, SECOND),
        &|| placed(&second, &twice),
        &|| placed(&refunds.join("twice.flag"), ""),
        &|| std::fs::remove_file(&second).unwrap(),
    ];
    let mut passes = Vec::new();
    for step in steps {
        step();
        let deployed = developing.until("deployed").pop().unwrap();
        passes.push((deployed, live(&url, &refunds)));
    }
    let refused = started(&url, "second", &session);
    let (rest, exit) = developing.told_to_end("TERM");

    let second_s = |change: &str| vec![("second".to_owned(), change.to_owned())];
    let made: Vec<_> = passes
        .iter()
        .map(|(deployed, _)| changes(deployed))
        .collect();
    let all = ["added", "changed", "changed", "retired"].map(second_s);
    assert_eq!(made, all);
    assert_eq!(
        passes[2].0["changes"][0]["differs"],
        json!({"nodes": [], "fields": [], "kinds": ["refunds.note@1"]})
    );
    for (deployed, (revisions, planned)) in &passes {
        assert_eq!(planned, &json!([]), "{deployed}");
        for (workflow, run, document) in revisions {
            assert_eq!(run, &json!(document), "{workflow} after {deployed}");
            let told = (deployed["changes"].as_array().unwrap().iter())
                .filter(|change| change["workflow"] == json!(workflow));
            for change in told {
                assert_eq!(change["revision"], json!(document), "{deployed}");
            }
        }
    }
    assert_eq!(
        (
            &refused["error"]["reason"],
            &refused["error"]["details"]["step"]
        ),
        (&json!("start_refused"), &json!("workflow")),
        "{refused}"
    );
    assert_eq!((rest, exit), (vec![END.to_owned()], Some(0)));
}

/// A change that leaves a finding, after which a worker's program gives no manifests, or whose plan is a refusal, changes nothing that is live, and the workers' programs that ran go on; the next change that passes ends them and starts them again (law W4).
///
/// Scenario: once `dev` is ready over a project whose second worker's program writes its process id to `.saying.id` and a line on each stream, and both lines are told, a document with no name is added; it is removed; then `broken.flag` is added, so that the program gives no manifests; then it is removed; then, once both lines are told again, a second document of the workflow `refunds` is added, and once that is answered, `code.txt`.
///
/// Expected behavior:
/// - the document with no name gives `checked` with its findings, and no deployment;
/// - its removal gives `checked` with none, then `deployed`;
/// - `broken.flag` gives `refused` with `manifests_not_given`, and no deployment;
/// - until then, no program ended and none wrote again, and the second worker's program, by its process id, runs a second after the refusal; its removal gives `deployed`, then `reloaded` with 2 programs, which write their lines again;
/// - the second document gives `checked` with no finding, then `refused` with `deployment_refused`: a change of documents alone, whose deployment is refused;
/// - `code.txt` gives `checked` with no finding, then `refused` with `deployment_refused` by the plan, and no deployment; the second worker's program that was started again, by its process id, runs a second after it.
#[test]
fn a_change_that_is_refused_changes_nothing() {
    let refunds = project("changing-refused", Workers::Saying);
    let flag = refunds.join("broken.flag");

    let (developing, _ready) = Developing::ready(&refunds);
    let _told = (developing.until("said"), developing.until("said"));
    placed(&refunds.join("broken.workflow.json"), r#"{"kinegraph": 1}"#);
    let found = developing.until("checked");
    std::fs::remove_file(refunds.join("broken.workflow.json")).unwrap();
    let mended = developing.until("deployed");
    placed(&flag, "");
    let not_given = developing.until("refused");
    let id = refunds.join(".saying.id");
    let went_on = !within(Duration::from_secs(1), || !alive(&id));
    std::fs::remove_file(&flag).unwrap();
    let reloaded = developing.until("reloaded");
    let told = (developing.until("said"), developing.until("said"));
    placed(&refunds.join("twice.workflow.json"), DOCUMENT);
    let deployed_twice = developing.until("refused");
    placed(&refunds.join("code.txt"), "x");
    let planned = developing.until("refused");
    let planned_on = !within(Duration::from_secs(1), || !alive(&id));
    developing.signal("TERM");

    assert_eq!(names(&found), ["checked"]);
    assert!(found[0]["count"].as_u64().unwrap() > 0, "{found:?}");
    assert_eq!(names(&mended), ["checked", "deployed"], "{mended:?}");
    assert_eq!(names(&not_given), ["refused"], "{not_given:?}");
    assert_eq!(not_given[0]["error"]["reason"], "manifests_not_given");
    assert!(
        went_on,
        "the second worker's program ended after the refusal"
    );
    assert_eq!(
        names(&reloaded)[reloaded.len() - 2..],
        ["deployed", "reloaded"]
    );
    assert!(!names(&reloaded).contains(&"said") && !names(&reloaded).contains(&"worker"));
    assert_eq!(reloaded.last().unwrap()["workers"], 2);
    assert_eq!(
        (
            &told.0.last().unwrap()["worker"],
            &told.1.last().unwrap()["worker"]
        ),
        (&json!(2), &json!(2))
    );
    assert_eq!(
        names(&deployed_twice),
        ["checked", "refused"],
        "{deployed_twice:?}"
    );
    assert_eq!(deployed_twice[0]["count"], 0);
    assert_eq!(deployed_twice[1]["error"]["reason"], "deployment_refused");
    assert_eq!(names(&planned), ["checked", "refused"], "{planned:?}");
    assert_eq!(planned[0]["count"], 0);
    assert_eq!(planned[1]["error"]["reason"], "deployment_refused");
    assert!(
        planned_on,
        "the second worker's program ended after the plan's refusal"
    );
}

/// `dev` answers no change to a file whose name opens with a dot, to a scenario, the event file or the lock file, to what the folder's `.gitignore` ignores, to a folder with nothing in it that counts, or to what a link names; and a document written again with what it held is a change.
///
/// Scenario: a project's folder holds a `.gitignore` of `build/` and a link `notes.txt` to a file outside it; once `dev` is ready, `.hidden`, `refunds.scenario.json`, `event.json`, `build/out.txt` and the empty folder `empty` are written, the lock file is written again with its text, the link's file is written; and the document is written again with what it held, over its own bytes in place.
///
/// Expected behavior:
/// - `dev` writes `checked`, with no finding, and `deployed`, and nothing more before `end`: no pass of all four.
#[test]
fn what_dev_answers_no_change_to_starts_no_pass_of_all_four() {
    let refunds = project("changing-none", Workers::Refunds);
    let named = refunds.parent().unwrap().join("named.txt");
    std::fs::write(&named, "before").unwrap();
    std::os::unix::fs::symlink(&named, refunds.join("notes.txt")).unwrap();
    std::fs::write(refunds.join(".gitignore"), "build/\n").unwrap();

    let (developing, _ready) = Developing::ready(&refunds);
    let lock = std::fs::read_to_string(refunds.join("kinds.lock.json")).unwrap();
    placed(&refunds.join(".hidden"), "x");
    placed(&refunds.join("refunds.scenario.json"), "{}");
    placed(&refunds.join("event.json"), "{}");
    std::fs::create_dir(refunds.join("build")).unwrap();
    placed(&refunds.join("build").join("out.txt"), "x");
    std::fs::create_dir(refunds.join("empty")).unwrap();
    placed(&refunds.join("kinds.lock.json"), &lock);
    std::fs::write(&named, "after, and longer").unwrap();
    rewritten(&refunds.join("refunds.workflow.json"));
    let passed = developing.until("deployed");
    let (rest, _exit) = developing.told_to_end("TERM");

    assert_eq!(names(&passed), ["checked", "deployed"], "{passed:?}");
    assert_eq!(passed[0]["count"], 0);
    assert_eq!(rest, [END]);
}

/// Whether the programs go on through a change of documents alone is judged by what the lock file states, each kind with its version and digest, and not by its spacing.
///
/// Scenario: once `dev` is ready over `refunds`, its lock file is written again with what it states, in another spacing; then the document is changed twice, one deployment after the other.
///
/// Expected behavior:
/// - each change gives `checked` and `deployed`, and nothing more comes before `end`: no `reloaded`;
/// - the lock file keeps its spacing.
#[test]
fn a_lock_file_in_another_spacing_is_the_one_beside_which_the_programs_run() {
    let refunds = project("changing-spacing", Workers::Refunds);
    let file = refunds.join("kinds.lock.json");

    let (developing, _ready) = Developing::ready(&refunds);
    let spaced = std::fs::read_to_string(&file)
        .unwrap()
        .replace('\n', "\n  ");
    placed(&file, &spaced);
    let document = refunds.join("refunds.workflow.json");
    placed(
        &document,
        &DOCUMENT.replace("Refund an order.", "Refund an order once."),
    );
    let first = developing.until("deployed");
    placed(
        &document,
        &DOCUMENT.replace("Refund an order.", "Refund an order twice."),
    );
    let second = developing.until("deployed");
    let (rest, _exit) = developing.told_to_end("TERM");

    assert_eq!(
        (names(&first), names(&second)),
        (vec!["checked", "deployed"], vec!["checked", "deployed"])
    );
    assert_eq!(rest, [END]);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), spaced);
}

/// A change of documents alone, where the lock file is not the one beside which `dev` last started the workers' programs, gets all four steps.
///
/// Scenario: once `dev` is ready over `refunds`, its lock file is written as one that holds no kind; then the document is changed.
///
/// Expected behavior:
/// - the change gives `deployed`, then `reloaded` with 1 program;
/// - the lock file is made again, and holds the kinds that the programs give.
#[test]
fn a_change_of_documents_beside_another_lock_file_gets_all_four() {
    let refunds = project("changing-other-lock", Workers::Refunds);
    let file = refunds.join("kinds.lock.json");

    let (developing, _ready) = Developing::ready(&refunds);
    let made = std::fs::read_to_string(&file).unwrap();
    placed(&file, "{\"lock\": 1, \"kinds\": []}\n");
    let document = refunds.join("refunds.workflow.json");
    placed(
        &document,
        &DOCUMENT.replace("Refund an order.", "Refund an order once."),
    );
    let passed = developing.until("reloaded");

    assert_eq!(
        names(&passed)[passed.len() - 2..],
        ["deployed", "reloaded"],
        "{passed:?}"
    );
    assert_eq!(passed.last().unwrap()["workers"], 1);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), made);
}

/// A change of documents alone, after a change of another file whose pass was refused, gets all four steps: the programs were not started again beside what that change made.
///
/// Scenario: once `dev` is ready over a project whose second worker's program gives no manifests while `broken.flag` is in the folder, and both its lines are told, `broken.flag` is added; then the document is changed.
///
/// Expected behavior:
/// - `broken.flag` gives `refused` with `manifests_not_given`;
/// - the change of the document gives `refused` with `manifests_not_given` again, and no `checked`.
#[test]
fn a_change_of_documents_after_a_refused_change_of_another_file_gets_all_four() {
    let refunds = project("changing-after-refused", Workers::Saying);

    let (developing, _ready) = Developing::ready(&refunds);
    let _told = (developing.until("said"), developing.until("said"));
    placed(&refunds.join("broken.flag"), "");
    let first = developing.until("refused");
    let document = refunds.join("refunds.workflow.json");
    placed(
        &document,
        &DOCUMENT.replace("Refund an order.", "Refund an order once."),
    );
    let second = developing.until("refused");

    assert_eq!(
        (names(&first), names(&second)),
        (vec!["refused"], vec!["refused"])
    );
    assert_eq!(
        (&first[0]["error"]["reason"], &second[0]["error"]["reason"]),
        (&json!("manifests_not_given"), &json!("manifests_not_given"))
    );
}

/// A line that would take its `said` event past an event's bound is cut to as many of its first characters as let the event fit, with `text_cut`.
///
/// Scenario: a project's folder holds `long.flag`, so that its second worker's program writes a line of 20,000 characters before its two lines.
///
/// Expected behavior:
/// - the first `said` holds `text_cut` `true` and a text that the line opens with, and is within 8192 bytes as it is written, and no more than a character short of them.
#[test]
fn a_line_past_an_event_s_bound_is_cut_to_fit() {
    let refunds = project("changing-long", Workers::Saying);
    std::fs::write(refunds.join("long.flag"), "").unwrap();
    let line = format!("{:>20000}", "long");

    let (developing, _ready) = Developing::ready(&refunds);
    let said = developing.until("said");
    let cut = said.last().unwrap();

    let written = format!("{}\n", serde_json::to_string(cut).unwrap()).len();
    assert_eq!(cut["text_cut"], json!(true), "{cut}");
    assert!(line.starts_with(cut["text"].as_str().unwrap()));
    assert!((8191..=8192).contains(&written), "{written}");
}

/// Where nothing else was written for 15 seconds, `dev` writes `heartbeat`. The test waits up to 30 seconds for it.
///
/// Scenario: `dev` is ready over a project whose worker's program writes nothing, and nothing changes.
///
/// Expected behavior:
/// - the event after `ready` is `heartbeat`, untrusted.
#[test]
fn dev_writes_a_heartbeat_after_15_seconds_of_nothing() {
    let refunds = project("changing-heartbeat", Workers::Refunds);

    let (developing, _ready) = Developing::ready(&refunds);
    let beat = developing.event();

    assert_eq!(beat, json!({"event": "heartbeat", "untrusted": true}));
}

/// A deployment that would take `deployed` past an event's bound holds `counts` in place of `changes`, and `read`, the invocation that reads it whole, of `dev`'s server and the space `dev`.
///
/// Scenario: once `dev` is ready over a project, `hold.flag` is added, so that its second worker's program holds the making of the pass; once it has made its mark, 200 documents of workflows of their own are written into the folder, and then the program is given its word, so that one deployment answers them all, however long their writing takes; and a `deployed` that holds `counts` is waited for past [`DEPLOYING`] `heartbeat`s.
///
/// Expected behavior:
/// - a `deployed` comes that holds `counts` with `added`, no `changes`, and `read`, whose command is `releases deployment` of its number with `--server` of `ready`'s `url` and `--space dev`.
#[test]
fn a_deployment_past_an_event_s_bound_is_told_by_its_counts() {
    let (refunds, mark, word) = holding("changing-counts");

    let (developing, ready) = Developing::ready(&refunds);
    placed(&refunds.join("hold.flag"), "");
    assert!(within(PATIENCE, || mark.exists()));
    for at in 0..200 {
        let name = format!("w{at:03}");
        let document = DOCUMENT.replace("\"refunds\"", &format!("\"{name}\""));
        placed(&refunds.join(format!("{name}.workflow.json")), &document);
    }
    std::fs::write(&word, "").unwrap();
    let counted = |event: &Value| event["event"] == "deployed" && event.get("counts").is_some();
    let cut = developing.until_within(counted, DEPLOYING);

    let deployed = cut.last().unwrap();
    let read = format!(
        "kinegraph releases deployment {} --server {} --space dev",
        deployed["number"],
        ready["url"].as_str().unwrap()
    );
    assert!(
        deployed["counts"]["added"].as_u64().unwrap() > 0,
        "{deployed}"
    );
    assert_eq!(
        (deployed.get("changes"), &deployed["read"]["command"]),
        (None, &json!(read))
    );
}
