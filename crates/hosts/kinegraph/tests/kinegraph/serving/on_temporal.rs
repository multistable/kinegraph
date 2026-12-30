// SPDX-License-Identifier: Apache-2.0
//! A server of the Temporal runner that the built program runs (temporal §1): over Temporal's development server, which each test that needs one starts as `dev_process.rs` starts it, in memory on a free port of `127.0.0.1`, and stops with the test; or with no Temporal where none is needed. Each server is in development, in a folder of the test's own, with settings that name the Temporal runner and where Temporal is reached, written there.

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use output::{Layer, ProgramRefusal, SettingRefusal, SettingsRefused};
use serde_json::{Value, json};

use crate::dev_process::{DevProcess, NAMESPACE, free_port};
use crate::running::{END, PATIENCE, Running, posted, sent, within};
use crate::shared::folder;
use crate::starting::{refused_in, said_of};

/// How long a held read of the tests waits for a change: a minute, past the tests' patience, so that one answered within that patience was woken.
const A_MINUTE: u64 = 60;

/// How long the tests' workflow waits: long enough that a read held after its first step is held before its second.
const PAUSE_SECONDS: u64 = 5;

/// The longest that a server stopped by `SIGINT` takes to end: the Temporal runner's serving ends within 9 seconds of its stop, and the server once it has.
const INTERRUPTED: Duration = Duration::from_secs(10);

/// The longest that a server stopped by `SIGTERM` takes to end: 5 seconds served on, and the drain's 10 (command line §1).
const TERMINATED: Duration = Duration::from_secs(15);

/// How long after Temporal's development server listens a run started while Temporal was away may take to complete: the runner's next try comes at most a minute after its last, its waits doubling from a second to a minute; that try may take 10 seconds to open its connection; and the tests' patience is left for the look that starts the run and for the run, which waits 5 seconds.
const AFTER_READY: Duration = Duration::from_secs(60 + 10 + 30);

/// How many ports, each free as it is chosen, a test that starts its development server on a port that it chose tries before it fails for none that its server kept.
const PORTS: usize = 3;

/// Writes, in the folder `at`, settings that name the Temporal runner, reached at `address` in the Temporal namespace `namespace`, beside the settings of `beside`, and returns the file's path.
pub(crate) fn temporal_settings(
    at: &Path,
    beside: &str,
    address: &str,
    namespace: &str,
) -> PathBuf {
    let file = at.join("temporal.toml");
    let runner = format!(
        "\n[runner]\nkind = \"temporal\"\n\n[runner.temporal]\naddress = \"{address}\"\nnamespace = \"{namespace}\"\n"
    );
    fs::write(&file, format!("{beside}{runner}")).unwrap();
    file
}

/// Returns an address of `127.0.0.1` on a port that is free as it is chosen, where no Temporal is reached.
pub(crate) fn away() -> String {
    format!("127.0.0.1:{}", free_port())
}

/// Starts a server in development in the folder `at`, of the Temporal runner reached at `address` in the namespace `namespace`, and returns it with its address, once it says that it listens.
pub(super) fn ready_on(at: &Path, address: &str, namespace: &str) -> (Running, SocketAddr) {
    let settings = temporal_settings(at, "", address, namespace);
    let path = settings.to_str().unwrap();
    Running::ready_in(at, &["--config", path, "--listen", "127.0.0.1:0"])
}

/// A workflow of no job, which waits [`PAUSE_SECONDS`] after its start and then ends with `{"done": true}`.
fn paused() -> Value {
    json!({
        "kinegraph": 1,
        "name": "paused",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "pause", "kind": "wait@1", "with": {"duration_seconds": PAUSE_SECONDS}},
        ],
        "edges": [{"from": "start", "to": "pause"}],
        "output": {"done": true},
    })
}

/// Deploys [`paused`] in `shop` of the server at `address`, starts a run of it, and returns the deployment's answer's status and the start's answer read as JSON.
fn deployed_and_started(address: SocketAddr) -> (u16, Value) {
    let deployment = json!({"workflows": [{"document": paused()}], "manifests": []});
    let body = deployment.to_string();
    let deployed = posted(address, "releases/deploy", "", body.as_bytes());
    let start = json!({"workflow": "paused", "event": {}}).to_string();
    let started = posted(address, "runs/start", "", start.as_bytes()).json();
    (deployed.status, started)
}

/// Returns what `/v1/spaces/shop/runs/read` of `body` answers at `address`: its status, and its body read as JSON.
///
/// # Panics
///
/// Where no answer comes within the tests' patience.
fn read(address: SocketAddr, body: &Value) -> (u16, Value) {
    let path = "POST /v1/spaces/shop/runs/read";
    let answer = sent(address, path, "", body.to_string().as_bytes());
    (answer.status, answer.json())
}

/// Returns whether `run` at `address` comes to be `completed` within `time`, and its record as last read.
fn completed(address: SocketAddr, run: &Value, time: Duration) -> (bool, Value) {
    let mut record = Value::Null;
    let done = within(time, || {
        record = read(address, &json!({"run": run})).1;
        record["run"]["status"] == "completed"
    });
    (done, record)
}

/// A server of the Temporal runner carries a run out on Temporal, and a read held on it is answered at a write of the run's record that the runner made, which wakes it (temporal §1, API §6).
///
/// Scenario: Temporal's development server; a server of the Temporal runner over it, in its namespace `default`; a workflow of no job that waits 5 seconds is deployed in `shop` and a run of it started; the run is read until its first step is kept; a read past that step's number, which waits a minute, is asked; then the run is read until it completes; the server is sent `SIGINT`.
///
/// Expected behavior:
/// - the deployment is answered 200, and the run is `started`;
/// - the run's first step is kept within the tests' patience;
/// - the held read is answered within the tests' patience, shorter than its wait, so it was woken: 200, with a record numbered past the one that it was held after;
/// - the run completes, with the output that the document states;
/// - the server ends within 10 seconds, its last line `end`, which ended well, and exits 0.
///
/// It breaks where the server does not poll the runner's serving, so no run is carried out, and where the runner is handed waiters other than those of the routes, so a held read is woken by nothing.
#[test]
fn a_run_on_temporal_completes_and_a_held_read_is_answered_at_its_write() {
    let temporal = DevProcess::listening();
    let at = folder("temporal-carried");
    let (mut running, address) = ready_on(&at, &temporal.address(), NAMESPACE);

    let (deployed, started) = deployed_and_started(address);
    let run = started["run"].clone();
    let mut number = 1;
    let stepped = within(PATIENCE, || {
        number = read(address, &json!({"run": run})).1["number"]
            .as_u64()
            .unwrap_or(1);
        number > 1
    });
    let held = read(
        address,
        &json!({"run": run, "after": number, "wait_seconds": A_MINUTE}),
    );
    let (done, record) = completed(address, &run, PATIENCE);
    running.signal("INT");
    let ended = running.ended(INTERRUPTED);

    assert_eq!(deployed, 200);
    assert_eq!(started["verdict"], "started", "{started}");
    assert!(stepped, "the run's first step was not kept");
    assert_eq!(held.0, 200, "{}", held.1);
    assert!(held.1["number"].as_u64().unwrap() > number, "{}", held.1);
    assert!(done, "{record}");
    assert_eq!(record["run"]["output"], json!({"done": true}));
    assert!(
        ended.is_some(),
        "the server did not end within {INTERRUPTED:?}"
    );
    let (lines, _) = running.rest();
    assert_eq!(lines.last().map(String::as_str), Some(END));
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
}

/// A run started while Temporal cannot be reached is kept, and carried out once Temporal is reached: the runner's serving tries again, and its look starts each run that no server carried out (temporal §1, §8).
///
/// Scenario: a port of `127.0.0.1` that is free; a server of the Temporal runner reached there, where nothing listens; a workflow of no job that waits 5 seconds is deployed in `shop` and a run of it started; then Temporal's development server is started on that port, and waited for however long it takes to listen; the run is read until it completes, for as long as the runner's next try, the look and the run take after that. Where the development server ends, as where another process took the port in between, all of it is begun again on another port, at most three times.
///
/// Expected behavior:
/// - the run is `started`, though Temporal cannot be reached;
/// - the run completes within [`AFTER_READY`] of the development server's listening, with the output that the document states, while the development server runs.
///
/// It breaks where the server does not poll the runner's serving.
#[test]
fn a_run_started_while_temporal_is_away_completes_once_temporal_is_reached() {
    let mut lost = Vec::new();
    for attempt in 0..PORTS {
        let port = free_port();
        let at = folder(&format!("temporal-away-{attempt}"));
        let (_running, address) = ready_on(&at, &format!("127.0.0.1:{port}"), NAMESPACE);
        let (deployed, started) = deployed_and_started(address);
        assert_eq!(deployed, 200);
        assert_eq!(started["verdict"], "started", "{started}");

        let temporal = match DevProcess::listening_at(port) {
            Ok(temporal) => temporal,
            Err(ended) => {
                lost.push((port, ended));
                continue;
            }
        };
        let (done, record) = completed(address, &started["run"], AFTER_READY);
        if let (false, Some(ended)) = (done, temporal.ended()) {
            lost.push((port, ended));
            continue;
        }

        assert!(done, "{record}");
        assert_eq!(record["run"]["output"], json!({"done": true}));
        assert!(temporal.ended().is_none());
        return;
    }
    panic!("each development server ended on its port, taken in between: {lost:?}");
}

/// A server of the Temporal runner serves none of the worker's three calls: a request for one names no route there (API §7.1), with Temporal reached or not; and, stopped by `SIGINT` while Temporal cannot be reached, it ends at once.
///
/// Scenario: a server of the Temporal runner reached on a free port of `127.0.0.1`, where nothing listens; as the development identity, `take`, `beat` and `settle` are asked in `shop`, each with a body that the local runner's server takes; then the server is sent `SIGINT`.
///
/// Expected behavior:
/// - each is answered 404, the problem `unknown_route`;
/// - the server ends within 10 seconds, its last line `end`, which ended well, and exits 0.
///
/// It breaks where `SIGINT` does not stop the runner's serving, which tries to connect for as long as the server runs. That the table of calls holds none of the three is `a_server_of_the_temporal_runner_serves_each_call_but_the_worker_s_three`'s, of `route.rs`; with them in it, the route's arm still names no route.
#[test]
fn a_server_of_the_temporal_runner_names_no_route_for_the_worker_s_calls() {
    let at = folder("temporal-worker-calls");
    let (mut running, address) = ready_on(&at, &away(), NAMESPACE);
    let bodies = [
        ("runs/take", crate::running::take(1)),
        (
            "runs/beat",
            json!({"protocol": 1, "name": "refunds-1", "attempt": "a"}),
        ),
        (
            "runs/settle",
            json!({"protocol": 1, "name": "refunds-1", "attempt": "a", "outcome": {"ok": {}}}),
        ),
    ];

    let answered: Vec<(u16, String)> = (bodies.iter())
        .map(|(call, body)| {
            let answer = posted(address, call, "", body.to_string().as_bytes());
            (answer.status, answer.reason())
        })
        .collect();
    running.signal("INT");
    let ended = running.ended(INTERRUPTED);

    let unknown = (404, "unknown_route".to_owned());
    assert_eq!(answered, [unknown.clone(), unknown.clone(), unknown]);
    assert!(
        ended.is_some(),
        "the server did not end within {INTERRUPTED:?}"
    );
    let (lines, _) = running.rest();
    assert_eq!(lines.last().map(String::as_str), Some(END));
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
}

/// A server of the Temporal runner that serves Temporal's queue ends once it is stopped: within 10 seconds of `SIGINT`, its serving's bound, and within 15 seconds of `SIGTERM`, whose drain it serves on through (command line §1).
///
/// Scenario: Temporal's development server; a server of the Temporal runner over it, which serves its queue once a run of a workflow of no job is started and has kept its first step; it is sent `SIGINT`; then a second server, the same way, is sent `SIGTERM`.
///
/// Expected behavior:
/// - the first ends within 10 seconds, and the second within 15;
/// - each's last line is `end`, which ended well, and each exits 0.
///
/// It breaks where `SIGINT` does not stop the runner's serving, which keeps the server for as long as Temporal serves it.
#[test]
fn a_server_of_the_temporal_runner_ends_within_its_bound_once_a_signal_stops_it() {
    let temporal = DevProcess::listening();
    let mut ends = Vec::new();
    for (signal, bound) in [("INT", INTERRUPTED), ("TERM", TERMINATED)] {
        let at = folder(&format!("temporal-stopped-{signal}"));
        let (mut running, address) = ready_on(&at, &temporal.address(), NAMESPACE);
        let (_, started) = deployed_and_started(address);
        let run = started["run"].clone();
        let stepped = within(PATIENCE, || {
            read(address, &json!({"run": run})).1["number"].as_u64() > Some(1)
        });

        running.signal(signal);
        let ended = running.ended(bound);

        let lines = if ended.is_some() {
            running.rest().0
        } else {
            Vec::new()
        };
        ends.push((
            signal,
            stepped,
            ended.and_then(|status| status.code()),
            lines.last().cloned(),
        ));
    }

    assert_eq!(
        ends,
        [
            ("INT", true, Some(0), Some(END.to_owned())),
            ("TERM", true, Some(0), Some(END.to_owned())),
        ]
    );
}

/// A server whose worker of Temporal's is refused ends: Temporal's library ends the server's worker, so the runner can carry out no command of the server's runs, and the server writes `end` with the refusal `runner_refused`, which holds what the runner said, and exits with that refusal's class (temporal §1, command line §5).
///
/// Scenario: Temporal's development server; a server of the Temporal runner over it, in the Temporal namespace `nowhere`, which the development server does not hold; it is read once it says that it listens.
///
/// Expected behavior:
/// - after `ready`, it ends within the tests' patience, with no signal sent;
/// - its last line is `end`, which ended badly: `runner_refused`, of code `refused`, whose `said` is what the runner said, that Temporal's library ended the server's worker, with the reason's fix, and a next action that describes `serve`;
/// - it exits 4, `refused`.
///
/// It breaks where the server serves on once its runner's serving has ended.
#[test]
fn a_server_whose_worker_of_temporal_s_is_refused_ends_and_says_why() {
    let temporal = DevProcess::listening();
    let at = folder("temporal-refused");

    let (mut running, _address) = ready_on(&at, &temporal.address(), "nowhere");
    let ended = running.ended(PATIENCE);

    assert!(ended.is_some(), "the server served on");
    let (lines, _) = running.rest();
    let end: Value = serde_json::from_str(lines.last().unwrap()).unwrap();
    assert_eq!((&end["event"], &end["ok"]), (&json!("end"), &json!(false)));
    let error = &end["error"];
    assert_eq!(
        (&error["code"], &error["reason"]),
        (&json!("refused"), &json!("runner_refused"))
    );
    let said = error["details"]["said"].as_str().unwrap_or_default();
    assert!(
        said.starts_with("Temporal's library ended the server's worker:"),
        "{end}"
    );
    assert!(
        end["fix"].as_str().is_some_and(|fix| !fix.is_empty()),
        "{end}"
    );
    assert_eq!(
        end["next_actions"][0]["command"],
        "kinegraph describe serve"
    );
    assert_eq!(ended.and_then(|status| status.code()), Some(4));
}

/// A server given an address of Temporal's of which no URL can be written does not start: its settings refuse the address, as every setting that does not pass is refused, before the store is reached (settings §4, command line §5).
///
/// Scenario: in a folder of its own, a server in development is given settings that name the Temporal runner reached at `999.0.0.1:7233`, whose host the URL standard reads as an IPv4 address out of range.
///
/// Expected behavior:
/// - its one line is `settings_refused` of one setting, `runner.temporal.address` from the file, with the change that a host and a port need, followed by the descriptions of `serve` and of the program;
/// - nothing on standard error, and exit 6, `invalid_input`;
/// - the folder holds the settings' file alone: no store was made.
///
/// It breaks where the settings take the address, and the runner then refuses it: the server says one line on standard error and exits 1, with its store made.
#[test]
fn a_server_given_an_address_of_which_no_url_can_be_written_is_refused_by_its_settings() {
    let at = folder("temporal-no-url");
    let settings = temporal_settings(&at, "", "999.0.0.1:7233", NAMESPACE);

    let refused = refused_in(&at, &["--config", settings.to_str().unwrap()]);

    let change =
        "Write `runner.temporal.address` in the file as a host and a port, as `127.0.0.1:7233`.";
    let refusal = ProgramRefusal::SettingsRefused(SettingsRefused {
        count: 1,
        settings: vec![SettingRefusal::new(
            "runner.temporal.address",
            Layer::File,
            change.to_owned(),
        )],
    });
    assert_eq!(refused, said_of(&refusal, 6));
    let held: Vec<_> = (fs::read_dir(&at).unwrap())
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(held, ["temporal.toml"]);
}
