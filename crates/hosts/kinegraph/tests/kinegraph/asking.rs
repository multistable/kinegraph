// SPDX-License-Identifier: Apache-2.0
//! The leaves that ask a server, `runs start`, `runs read`, `runs wait` and `runs message`, run as their caller runs them against a server that the built program runs: what they say of a run, what a server's problem and an unreachable server become, and a record past the bound of a line; in `judging`, the order in which they are judged; in `messaging`, a run that waits, is sent a message, and ends; and, in `releasing`, the leaves of releases.
//!
//! Each server is in a folder of the test's own, so its store is its own, and holds the thin workflow of the runner port's cases, deployed with the manifest of its refund.

use std::io::Write as _;
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

use runner::cases;
use serde_json::{Value, json};

use crate::running::{DEVELOPMENT, PATIENCE, Running, posted, take, thin, within};
use crate::shared::folder;

mod judging;
mod messaging;
mod releasing;
mod waiting;

/// Returns the one line that the program writes when run with `words` in the folder `at`, with no variable but `variables`, and its exit.
fn ran(at: &Path, words: &[&str], variables: &[(&str, &str)]) -> (Value, Option<i32>) {
    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .env_clear()
        .envs(variables.iter().copied())
        .current_dir(at)
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&ran.stdout);
    assert_eq!(
        (
            out.lines().count(),
            String::from_utf8_lossy(&ran.stderr).as_ref()
        ),
        (1, ""),
        "{out}"
    );
    (serde_json::from_str(&out).unwrap(), ran.status.code())
}

/// Returns the one line that the program writes when run with `words` in the folder `at`, with no variable, and `input` on its standard input, and its exit.
fn ran_given(at: &Path, words: &[&str], input: &[u8]) -> (Value, Option<i32>) {
    let mut running = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(words)
        .env_clear()
        .current_dir(at)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    running.stdin.take().unwrap().write_all(input).unwrap();
    let ran = running.wait_with_output().unwrap();
    let out = String::from_utf8_lossy(&ran.stdout);
    assert_eq!(String::from_utf8_lossy(&ran.stderr), "", "{out}");
    (serde_json::from_str(&out).unwrap(), ran.status.code())
}

/// Returns a server in development in a folder of its own, named `name`, with the thin workflow deployed, and its folder.
fn deployed(name: &str) -> (Running, SocketAddr, std::path::PathBuf) {
    let at = folder(name);
    let (running, address) = Running::ready_in(&at, &DEVELOPMENT);
    let case = (cases().into_iter())
        .find(|case| case.name == "thin_big")
        .unwrap();
    let manifests: Vec<Value> = (case.manifests.iter())
        .map(|text| serde_json::from_str(text).unwrap())
        .collect();
    let body = json!({"workflows": [{"document": thin(&json!({}))}], "manifests": manifests});
    let deployed = posted(address, "releases/deploy", "", body.to_string().as_bytes());
    assert_eq!(deployed.status, 200);
    (running, address, at)
}

/// The published results of the program's own leaves, among them what `runs read` gives.
const RESULTS: &str = include_str!("../../../../../contracts/schemas/results.v1.json");

/// Returns whether `value` passes what `runs read` names as its result's schema, `results.v1.json#/$defs/ReadResult`.
fn is_read_result(value: &Value) -> bool {
    let mut schema: Value = serde_json::from_str(RESULTS).unwrap();
    schema["$ref"] = json!("#/$defs/ReadResult");
    schema.as_object_mut().unwrap().remove("anyOf");
    jsonschema::validator_for(&schema).unwrap().is_valid(value)
}

/// Returns the commands of the next actions of `line`.
fn commands(line: &Value) -> Vec<String> {
    (line["next_actions"].as_array().unwrap().iter())
        .map(|action| action["command"].as_str().unwrap().to_owned())
        .collect()
}

/// `runs start` starts a run and gives its id, its next actions wait for the run and read its record, the second as it is written, and a start of the same key names the same run.
///
/// Scenario: a server holds the thin workflow; `runs start thin` is run with an event, a key, `--server` and `--space shop`; its second next action is run as it is written; then the start is run again, with the same key.
///
/// Expected behavior:
/// - the start exits 0, its result `started` with the run's id, its line naming the server from its option and the space from its option;
/// - its next actions are `kinegraph runs wait <run> --server <server> --space shop`, then `kinegraph runs read` of the same; the second exits 0 with the run's record, untrusted, whose run is the one started;
/// - the second start's result is `duplicate`, with the same run;
/// - the second start's next actions are the first's, in their order.
#[test]
fn runs_start_starts_a_run_and_its_next_action_reads_it() {
    let (_running, address, at) = deployed("asking-start");
    let server = format!("http://{address}");
    let start = [
        "runs",
        "start",
        "thin",
        "--event",
        r#"{"cents": 500}"#,
        "--key",
        "order-1",
        "--server",
        &server,
        "--space",
        "shop",
    ];

    let (started, exit) = ran(&at, &start, &[]);
    let run = started["result"]["run"].as_str().unwrap().to_owned();
    let wait = format!("kinegraph runs wait {run} --server {server} --space shop");
    let read = format!("kinegraph runs read {run} --server {server} --space shop");
    let words: Vec<&str> = read.split(' ').skip(1).collect();
    let (record, read_exit) = ran(&at, &words, &[]);
    let (again, _) = ran(&at, &start, &[]);

    assert_eq!(exit, Some(0));
    assert_eq!(started["result"]["verdict"], "started");
    assert_eq!(
        (&started["server"], &started["space"]),
        (
            &json!({"value": server, "source": "option"}),
            &json!({"value": "shop", "source": "option"})
        )
    );
    assert_eq!(commands(&started), [wait, read]);
    assert_eq!(read_exit, Some(0));
    assert_eq!(record["untrusted"], true);
    assert_eq!(record["result"]["run"]["run"], json!(run));
    assert_eq!(
        (&again["result"]["verdict"], &again["result"]["run"]),
        (&json!("duplicate"), &json!(run))
    );
    assert_eq!(commands(&again), commands(&started));
}

/// `runs start --event @-` reads its event from standard input, and the run carries it.
///
/// Scenario: a server holds the thin workflow; `runs start thin --event @-` is run with the event on standard input; the run's record is read.
///
/// Expected behavior:
/// - the start exits 0, `started`;
/// - the record's run holds as its input the event that standard input held.
#[test]
fn runs_start_reads_its_event_from_standard_input() {
    let (_running, address, at) = deployed("asking-input");
    let server = format!("http://{address}");
    let asked = ["--server", server.as_str(), "--space", "shop"];

    let (started, exit) = ran_given(
        &at,
        &[&["runs", "start", "thin", "--event", "@-"][..], &asked].concat(),
        br#"{"cents": 700}"#,
    );
    let run = started["result"]["run"].as_str().unwrap().to_owned();
    let (record, _) = ran(&at, &[&["runs", "read", &run][..], &asked].concat(), &[]);

    assert_eq!(
        (&started["result"]["verdict"], exit),
        (&json!("started"), Some(0))
    );
    assert_eq!(record["result"]["run"]["input"], json!({"cents": 700}));
}

/// `runs read` gives the next action that reads what changes next for as long as the run has not ended, an update that leaves out the run's own fields among its replies, and none once it has.
///
/// Scenario: a run of the thin workflow is started and read whole until its status says running; it is read again with `--after` its number, which nothing changed after, so the update holds no `run`; that update's first next action is run as it is written, while a worker takes the run's job and settles it; the run is then read, whole, once it has completed.
///
/// Expected behavior:
/// - the run is read running within the test's bound;
/// - the update holds no `run`, and its first next action reads the run that the leaf asked about after the same number, held for 60 seconds, of the same server and space;
/// - that next action, run as it is written, exits 0 with what changed after the number, once the worker took the job;
/// - the record of the completed run has no such next action: its one next action describes `runs read`.
#[test]
fn runs_read_reads_on_until_the_run_has_ended() {
    let (_running, address, at) = deployed("asking-reads-on");
    let server = format!("http://{address}");
    let asked = ["--server", server.as_str(), "--space", "shop"];
    let (started, _) = ran(
        &at,
        &[
            &["runs", "start", "thin", "--event", r#"{"cents": 500}"#][..],
            &asked,
        ]
        .concat(),
        &[],
    );
    let run = started["result"]["run"].as_str().unwrap().to_owned();
    let mut whole = Value::Null;
    let running = within(PATIENCE, || {
        (whole, _) = ran(&at, &[&["runs", "read", &run][..], &asked].concat(), &[]);
        whole["result"]["run"]["status"] == "running"
    });
    let number = whole["result"]["number"].to_string();

    let (update, _) = ran(
        &at,
        &[&["runs", "read", &run, "--after", &number][..], &asked].concat(),
        &[],
    );
    let held = commands(&update)[0].clone();
    let reading = {
        let at = at.clone();
        thread::spawn(move || {
            let words: Vec<&str> = held.split(' ').skip(1).collect();
            ran(&at, &words, &[])
        })
    };
    let taken = posted(address, "runs/take", "", take(5).to_string().as_bytes()).json();
    let job = &taken["jobs"][0];
    let settle = json!({"protocol": 1, "key": job["key"], "attempt": job["attempt"], "result": {"refund_id": "r1"}});
    let settled = posted(address, "runs/settle", "", settle.to_string().as_bytes());
    let (changed, changed_exit) = reading.join().unwrap();
    let mut ended = Value::Null;
    let completed = within(PATIENCE, || {
        (ended, _) = ran(&at, &[&["runs", "read", &run][..], &asked].concat(), &[]);
        ended["result"]["run"]["status"] == "completed"
    });

    assert!(running, "{whole}");
    assert_eq!(update["result"].get("run"), None, "{update}");
    assert_eq!(
        commands(&update)[0],
        format!(
            "kinegraph runs read {run} --after {number} --wait-seconds 60 --server {server} --space shop"
        )
    );
    assert_eq!(changed_exit, Some(0), "{changed}");
    assert!(
        changed["result"]["number"].as_u64() > whole["result"]["number"].as_u64(),
        "{changed}"
    );
    assert_eq!(settled.status, 200);
    assert!(completed, "{ended}");
    assert_eq!(commands(&ended), ["kinegraph describe runs read"]);
}

/// A server's problem is carried whole, by its code and its exit.
///
/// Scenario: a server holds the thin workflow; `runs start` names a workflow that is not deployed, and `runs read` a run that is not there.
///
/// Expected behavior:
/// - the start is `start_refused`, of the class `refused`, and exits 4;
/// - the read is `not_found`, of the class `not_found`, and exits 3;
/// - each holds the `details` and the `fix` of the problem that the server answers the same call with.
#[test]
fn a_servers_problem_is_carried_whole() {
    let (_running, address, at) = deployed("asking-problems");
    let server = format!("http://{address}");

    let (start, start_exit) = ran(
        &at,
        &[
            "runs", "start", "orders", "--server", &server, "--space", "shop",
        ],
        &[],
    );
    let (read, read_exit) = ran(
        &at,
        &[
            "runs",
            "read",
            "never-started",
            "--server",
            &server,
            "--space",
            "shop",
        ],
        &[],
    );

    assert_eq!(
        (
            &start["error"]["reason"],
            &start["error"]["code"],
            start_exit
        ),
        (&json!("start_refused"), &json!("refused"), Some(4))
    );
    assert_eq!(
        (&read["error"]["reason"], &read["error"]["code"], read_exit),
        (&json!("not_found"), &json!("not_found"), Some(3))
    );
    for (line, call, body) in [
        (&start, "runs/start", json!({"workflow": "orders"})),
        (&read, "runs/read", json!({"run": "never-started"})),
    ] {
        let problem = posted(address, call, "", body.to_string().as_bytes()).json();
        assert_eq!(
            (&line["error"]["details"], &line["fix"]),
            (&problem["details"], &problem["fix"]),
            "{line}"
        );
    }
}

/// A server that no one listens for is `server_unreachable`, `connection_failed`, and exits 7.
///
/// Scenario: `runs read` asks a port of this machine that no one listens on, the listener that found it free let go before the program asks.
///
/// Expected behavior:
/// - its line is `server_unreachable`, whose `why` is `connection_failed` and whose `server` the address as it was parsed, and it exits 7.
#[test]
fn a_server_that_no_one_listens_for_is_connection_failed() {
    let at = folder("asking-unreachable");
    let port = (TcpListener::bind("127.0.0.1:0").unwrap().local_addr())
        .unwrap()
        .port();
    let server = format!("http://127.0.0.1:{port}");

    let (line, exit) = ran(
        &at,
        &[
            "runs",
            "read",
            "r1",
            "--server",
            &format!("{server}/"),
            "--space",
            "shop",
        ],
        &[],
    );

    assert_eq!(
        (&line["error"]["reason"], &line["error"]["details"], exit),
        (
            &json!("server_unreachable"),
            &json!({"server": server, "why": "connection_failed"}),
            Some(7)
        )
    );
}

/// A record past the bound of a line is given in part, and `--out` writes it whole.
///
/// Scenario: a run of the thin workflow is started with an event that holds a text of 10,000 characters, so that its record is past the 8 KiB of a result; it is read, then read with `--out record.json`.
///
/// Expected behavior:
/// - the read is cut: `result_cut`, and a result that holds the record's number, of its run the six fields that hold no content, and a count of each of its lists, and no event;
/// - `--out` writes the whole record, the text among it, and the line names the file with its bytes, and says that its result is untrusted;
/// - the cut and the whole record each pass the schema that `runs read` names;
/// - the cut's first next action reads what changes in the record after its number, of the same server and space, since the run has not ended;
/// - each line's next actions describe `runs read`.
#[test]
fn a_record_past_the_bound_is_given_in_part_and_whole_by_out() {
    let (_running, address, at) = deployed("asking-cut");
    let server = format!("http://{address}");
    let event = json!({"cents": 500, "note": "n".repeat(10_000)}).to_string();
    let asked = ["--server", server.as_str(), "--space", "shop"];
    let (started, _) = ran(
        &at,
        &[&["runs", "start", "thin", "--event", &event][..], &asked].concat(),
        &[],
    );
    let run = started["result"]["run"].as_str().unwrap().to_owned();

    let (cut, _) = ran(&at, &[&["runs", "read", &run][..], &asked].concat(), &[]);
    let (out, out_exit) = ran(
        &at,
        &[&["runs", "read", &run, "--out", "record.json"][..], &asked].concat(),
        &[],
    );

    assert_eq!(cut["result_cut"], true);
    let part = &cut["result"];
    assert_eq!(part["run"]["run"], json!(run));
    assert!(
        part["counts"]
            .as_object()
            .is_some_and(|counts| !counts.is_empty())
    );
    assert!(!part.to_string().contains("nnnnnnnnnn"));
    assert!(is_read_result(part), "{part}");
    assert_eq!((out_exit, &out["untrusted"]), (Some(0), &json!(true)));
    let whole = std::fs::read(at.join("record.json")).unwrap();
    assert!(is_read_result(&serde_json::from_slice(&whole).unwrap()));
    assert!(String::from_utf8_lossy(&whole).contains(&"n".repeat(10_000)));
    assert_eq!(out["result"]["bytes"], json!(whole.len()));
    assert_eq!(
        commands(&cut)[0],
        format!(
            "kinegraph runs read {run} --after {} --wait-seconds 60 --server {server} --space shop",
            part["number"]
        )
    );
    for line in [&cut, &out] {
        assert!(commands(line).contains(&"kinegraph describe runs read".to_owned()));
    }
}
