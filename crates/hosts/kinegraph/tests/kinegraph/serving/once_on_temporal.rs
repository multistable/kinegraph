// SPDX-License-Identifier: Apache-2.0
//! What a server of the Temporal runner does once, whatever is cut off or comes twice (Temporal runner §11): no worker starts one attempt's key twice, with workers stopped at random while they have work in hand (E3), and two starts of one key at one instant make one run, of one program (E2).
//!
//! What a run's program asked of Temporal, and which programs Temporal has, the pinned `temporal` says. Each server is in development, in a folder of the test's own, over a development server of Temporal's that the test starts.

use std::array::from_fn;
use std::collections::{BTreeMap, BTreeSet};
use std::future::pending;
use std::hash::{BuildHasher as _, RandomState};
use std::io::Write as _;
use std::iter::once;
use std::net::SocketAddr;
use std::pin::pin;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::thread;
use std::time::Duration;

use futures_util::future::{Either, select};
use sdk::{Effect, Worker};
use serde_json::{Value, json};
use tokio::sync::Notify;
use tokio::time::{sleep, timeout};

use super::by_one_worker::TEMPORAL;
use super::by_one_worker::given::{Order, Said, Served, Told, kind, told};
use super::on_temporal::temporal_settings;
use crate::dev_process::{DevProcess, NAMESPACE};
use crate::going_on::on_postgres::in_schema;
use crate::place::database;
use crate::running::{
    Answer, DEVELOPMENT, PATIENCE, Running, answered, opened, posted, request, within,
};
use crate::shared::folder;

/// The kind whose work the workers count.
const COUNTED: &str = "shop.count@1";

/// How many runs the workers do the jobs of.
const RUNS: usize = 3;

/// How many jobs each run hands out at once. All the jobs are more than the workers that are stopped can end, which is fewer than [`LATEST`] each, so each worker comes to its moment.
const JOBS: usize = 4;

/// How many places the workers that are stopped serve in, side by side: in each, one worker after another.
const PLACES: usize = 2;

/// How many workers are stopped in each place.
const STOPS: usize = 2;

/// How many attempts a worker holds at once.
const SLOTS: u8 = 2;

/// The latest of a worker's starts at which it is stopped.
const LATEST: usize = 3;

/// How long the work of an attempt takes, and the bound of how long after a start a worker is stopped.
const WORK: Duration = Duration::from_millis(100);

/// The `timeout_seconds` of each job, by which an attempt ends whose worker was stopped.
const LIMIT: u64 = 2;

/// How many attempts a job may have: more than end by their [`LIMIT`], one after another, within the tests' patience.
const ATTEMPTS: u64 = 20;

/// How many pairs of starts are sent to each server, each pair with a key of its own.
const ROUNDS: usize = 8;

/// When a worker is stopped.
#[derive(Clone, Copy, Debug)]
struct Moment {
    /// At which of the worker's own starts, counted from 1: that start's work is in hand as the worker is stopped.
    start: usize,
    /// How long after that start.
    after: Duration,
}

/// The moments of a run of the test, by the place of the worker that each stops, drawn from the randomness that the system gives a hash. A test that fails says them.
struct Draw([[Moment; STOPS]; PLACES]);

impl Draw {
    /// Draws the moments.
    fn drawn() -> Self {
        let random = RandomState::new();
        Self(from_fn(|place| {
            from_fn(|stop| {
                let [starts, lengths] = [0, 1].map(|of| random.hash_one((place, stop, of)));
                let longest = u64::try_from(WORK.as_millis()).unwrap();
                Moment {
                    start: 1 + usize::try_from(starts % LATEST as u64).unwrap(),
                    after: Duration::from_millis(lengths % longest),
                }
            })
        }))
    }
}

impl Drop for Draw {
    #[expect(
        clippy::print_stderr,
        reason = "a test that fails says its draw beside its panic, which libtest shows of a failed test alone"
    )]
    fn drop(&mut self) {
        if thread::panicking() {
            eprintln!("the workers' moments, by their places: {:?}", self.0);
        }
    }
}

/// The starts that the workers counted, in their order, each the job's key and the attempt's trace, which are what a kind's code is handed of its attempt. The test holds them, so they outlive each worker.
type Starts = Arc<Mutex<Vec<(String, String)>>>;

/// Returns [`COUNTED`] as one worker carries it: the first line of its work counts the start in `starts`, and the work then takes [`WORK`]. The work that the worker starts at the moment of `stop`, where it is given one, tells so once the moment comes, and never ends.
fn counted(starts: &Starts, stop: Option<(Moment, Arc<Notify>)>) -> Effect<Order, Said> {
    let starts = Arc::clone(starts);
    let own = AtomicUsize::new(0);
    kind(COUNTED, move |job, _order| {
        let trace = job.trace().unwrap_or_default().to_owned();
        starts.lock().unwrap().push((job.key().to_owned(), trace));
        let start = own.fetch_add(1, Ordering::Relaxed) + 1;
        let stop = stop.clone().filter(|(moment, _)| moment.start == start);
        async move {
            if let Some((moment, halt)) = stop {
                sleep(moment.after).await;
                halt.notify_one();
                return pending().await;
            }
            sleep(WORK).await;
            let words = "counted".to_owned();
            Ok(Said { words })
        }
    })
}

/// Serves, on this thread, with a worker told by `variables` that counts in `starts`, until `moment`, and then ends the worker's runtime with that start's work in hand: the worker is given no stop, and tells Temporal nothing, as one that dies tells it nothing. Returns whether the moment came within the tests' patience.
fn stopped_at(moment: Moment, starts: &Starts, variables: &[(&str, String)]) -> bool {
    let halt = Arc::new(Notify::new());
    let kind = counted(starts, Some((moment, Arc::clone(&halt))));
    let (worker, variables) = (
        Worker::default().max_jobs(SLOTS).carry(kind),
        told(variables),
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let came = runtime.block_on(async {
        let serving = worker.serve(&variables, pending());
        let halted = pin!(halt.notified());
        let first = timeout(PATIENCE, select(serving, halted)).await;
        matches!(first, Ok(Either::Right(_)))
    });
    drop(runtime);
    came
}

/// Returns a workflow, `counts`, that hands out [`JOBS`] jobs of [`COUNTED`] at once, each tried again at once where an attempt fails, and that then ends.
fn counting() -> Value {
    let calls = (1..=JOBS).map(|job| {
        json!({
            "id": format!("call{job}"),
            "kind": COUNTED,
            "with": {"order_id": {"$expr": "input.order_id"}},
            "timeout_seconds": LIMIT,
            "retry": {"attempts": ATTEMPTS, "first_seconds": 0},
        })
    });
    let start = json!({"id": "start", "kind": "on_start@1"});
    let nodes: Vec<Value> = once(start).chain(calls).collect();
    let edges = (1..=JOBS).map(|job| json!({"from": "start", "to": format!("call{job}")}));
    json!({
        "kinegraph": 1,
        "name": "counts",
        "nodes": nodes,
        "edges": edges.collect::<Vec<_>>(),
        "output": {"done": true},
    })
}

/// Returns what the pinned `temporal` answers to `words`, asked of `temporal`.
fn said_of(temporal: &DevProcess, words: &[&str]) -> String {
    let said = Command::new(TEMPORAL)
        .args(words)
        .args(["--address", &temporal.address()])
        .env_clear()
        .output()
        .unwrap();
    String::from_utf8(said.stdout).unwrap()
}

/// An attempt that a run's program asked Temporal for, as the program's history holds it.
#[derive(Debug)]
struct Asked {
    /// The attempt's key, as the machine writes it (machine §4): the list of the job's key and the attempt's number.
    key: String,
    /// The id of its activity.
    id: String,
}

/// Returns each attempt at a job of [`COUNTED`] that the program of `run` of `shop` asked `temporal` for, by its trace: one for each activity of the kind that the program's history holds as scheduled, read from the activity's argument.
fn asked_for(temporal: &DevProcess, run: &Value) -> BTreeMap<String, Asked> {
    let id = format!("shop/{}", run.as_str().unwrap());
    let words = ["workflow", "show", "--detailed", "--workflow-id", &id];
    let history = said_of(temporal, &words);
    let events = history.split("\n\n").map(|event| {
        let fields = event.lines().filter_map(|line| line.split_once(": "));
        fields.collect::<BTreeMap<_, _>>()
    });
    events
        .filter(|event| event.get("activityType.name") == Some(&COUNTED))
        .map(|event| {
            let (job, number) = (event["input[0].key"], event["input[0].attempt"]);
            let asked = Asked {
                key: format!("[{job},{number}]"),
                id: event["activityId"].to_owned(),
            };
            (event["input[0].trace"].to_owned(), asked)
        })
        .collect()
}

/// Returns the error type of each attempt that failed in `record`.
fn failures(record: &Value) -> Vec<String> {
    let firings = record["firings"].as_array().unwrap().iter();
    let attempts = firings.flat_map(|firing| firing["attempts"].as_array().into_iter().flatten());
    attempts
        .filter_map(|attempt| attempt["failure"]["type"].as_str())
        .map(str::to_owned)
        .collect()
}

/// No worker starts one attempt's key twice, though workers stop with work in hand: an attempt that a stopped worker had is ended by its own limit, and what a worker starts after it is the job's next attempt, which the machine asked for (Temporal runner §5, §11, E3).
///
/// A start is counted by the kind's own code, in the first line of its work, so it is the work that is counted, and no hand-out of Temporal's. A stop is the end of the worker's runtime, with a start's work in hand: the worker is given no stop, and gives nothing back, as one that dies. What a stop that is given to a worker does is `a_stop_ends_the_worker_on_temporal_and_settles_nothing`'s. That the id which the runner makes of a key is the key's SHA-256 is `a_key_s_id_is_the_sha_256_of_its_text_in_lower_case_hexadecimal`'s, among the runner's own tests.
///
/// Scenario: a server of the Temporal runner; three runs are started of a workflow that hands out four jobs of `shop.count@1` at once, each of a `timeout_seconds` of 2 and tried again at once; two workers of two slots each serve side by side, and each is stopped at a moment drawn for it, less than a tenth of a second after its first, its second or its third start, with that start's work in hand; a second worker takes the place of each as it is stopped, and is stopped so too; once the four are stopped, a last worker serves until every run has ended. The history of each run's program is then read, for the attempts that it asked for and the ids of their activities. A test that fails says the moments.
///
/// Expected behavior:
/// - each of the four workers comes to its moment, and the last one ends with no error at its stop;
/// - every run completes;
/// - each start is of an attempt that a program asked for, whose activity's id is made of the attempt's key and of no other text, by the function that the runner makes it by;
/// - no attempt's key was started twice;
/// - each job was started, and there is a start more for each stop at the least: the work in hand was lost with its worker, and its job was started again;
/// - of the runs' attempts, those that failed ended by a limit of their own, some as `attempt.timed_out`, and none by a failure that a worker gave: a worker that was stopped gave nothing back.
#[test]
fn no_attempt_is_started_twice_where_workers_are_stopped_at_random() {
    let served = Served::by(Told::Temporal, &folder("stopped-at-random"));
    let temporal = served.temporal.as_ref().unwrap();
    let draw = Draw::drawn();
    let starts = Starts::default();
    let last = (Worker::default().max_jobs(SLOTS)).carry(counted(&starts, None));
    served.deployed(&[counting()], &last);
    let runs = [(); RUNS].map(|()| served.started("counts"));

    let came = thread::scope(|scope| {
        let places = draw.0.map(|moments| {
            let (starts, variables) = (&starts, &served.variables);
            scope.spawn(move || moments.map(|moment| stopped_at(moment, starts, variables)))
        });
        places.map(|place| place.join().unwrap())
    });
    let working = served.worked(last);
    let records = runs.each_ref().map(|run| served.come_to(run, "completed"));
    let ended = working.stopped();
    let asked: BTreeMap<String, Asked> = (runs.iter())
        .flat_map(|run| asked_for(temporal, run))
        .collect();
    let starts = starts.lock().unwrap();

    assert_eq!(came, [[true; STOPS]; PLACES]);
    assert!(ended.is_ok(), "{ended:?}");
    let mut by_key: BTreeMap<&str, usize> = BTreeMap::new();
    for (job, trace) in starts.iter() {
        let Some(Asked { key, id }) = asked.get(trace) else {
            panic!("no program asked for the attempt at {job} started under {trace}");
        };
        assert!(key.starts_with(&format!("[{job},")), "{job}: {key}");
        assert_eq!(*id, runs::hashed(key), "the id of the activity of {key}");
        *by_key.entry(key).or_default() += 1;
    }
    let twice: Vec<_> = by_key.iter().filter(|(_, count)| **count > 1).collect();
    assert!(twice.is_empty(), "started more than once: {twice:?}");
    let jobs: BTreeSet<&str> = starts.iter().map(|(job, _)| job.as_str()).collect();
    assert_eq!(jobs.len(), RUNS * JOBS, "{jobs:?}");
    assert!(starts.len() >= RUNS * JOBS + PLACES * STOPS, "{starts:?}");
    let failed: BTreeSet<String> = records.iter().flat_map(failures).collect();
    assert!(failed.contains("attempt.timed_out"), "{failed:?}");
    let by_a_limit = ["attempt.no_worker", "attempt.timed_out"];
    let limited = (failed.iter()).all(|failure| by_a_limit.contains(&failure.as_str()));
    assert!(limited, "{failed:?}");
}

/// Sends two starts of the workflow `said` with the key `key` to the server at `address`, from two threads, each on a connection that it opened before, and which both are released at once to write on; and returns the two answers.
fn started_twice(address: SocketAddr, key: &str) -> [Answer; 2] {
    let body = json!({"workflow": "said", "event": {}, "key": key}).to_string();
    let path = "POST /v1/spaces/shop/runs/start";
    let start = request(address, path, "", body.as_bytes());
    let released = Barrier::new(2);
    let sending = || {
        let mut stream = opened(address, b"");
        released.wait();
        stream.write_all(&start).unwrap();
        answered(stream)
    };
    thread::scope(|scope| {
        [scope.spawn(sending), scope.spawn(sending)].map(|sent| sent.join().unwrap())
    })
}

/// Returns the id and the status of each program of a run that `temporal` has, live or ended, in the order of their ids: an id that names two executions stands twice.
fn programs(temporal: &DevProcess) -> Vec<(String, String)> {
    let of_runs = "WorkflowType = 'kinegraph.run'";
    let words = ["workflow", "list", "--output", "json", "--query", of_runs];
    let listed: Vec<Value> = serde_json::from_str(&said_of(temporal, &words)).unwrap_or_default();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    let mut programs: Vec<_> = (listed.iter())
        .map(|program| {
            let id = text(&program["execution"]["workflowId"]);
            (id, text(&program["status"]))
        })
        .collect();
    programs.sort();
    programs
}

/// Two starts of one workflow with one key, sent at one instant, make one run, of one program of Temporal's, and each is answered with it: one as `started`, and the other as `duplicate` (starts §3, API §7.1, Temporal runner §2, §11, E2).
///
/// Scenario: Temporal's development server; a server of the Temporal runner over it, whose store SQLite keeps, and then one whose store is in the tests' Postgres, where they have one; in each, a workflow of its trigger alone is deployed in `shop`, and eight times two starts of it with one key, another each time, are sent from two threads that are released at once; then Temporal is asked for every program of a run that it has, until each has completed.
///
/// Expected behavior:
/// - of each two starts, both are answered 200, one `started` and one `duplicate`, with one run;
/// - Temporal has one program for each key, whose id names that run, and no other; each completed.
#[test]
fn two_starts_of_one_key_at_one_instant_make_one_run_of_one_program() {
    let temporal = DevProcess::listening();
    let place = database("two_starts");
    let postgres = (place.as_ref()).map(|place| ("postgres", in_schema(place, "")));
    let said = json!({
        "kinegraph": 1,
        "name": "said",
        "nodes": [{"id": "start", "kind": "on_start@1"}],
        "edges": [],
        "output": {"done": true},
    });
    let deployment = json!({"workflows": [{"document": said}], "manifests": []}).to_string();
    let mut wanted = Vec::new();
    for (store, settings) in once(("sqlite", String::new())).chain(postgres) {
        let at = folder(&format!("two-starts-{store}"));
        let file = temporal_settings(&at, &settings, &temporal.address(), NAMESPACE);
        let words = ["--config", file.to_str().unwrap()];
        let (_running, address) = Running::ready_in(&at, &[&words[..], &DEVELOPMENT].concat());
        let deployed = posted(address, "releases/deploy", "", deployment.as_bytes());
        assert_eq!(deployed.status, 200, "{store}: {}", deployed.json());

        for round in 1..=ROUNDS {
            let answers = started_twice(address, &format!("order-{round}"));

            let statuses = answers.each_ref().map(|answer| answer.status);
            let [first, second] = answers.map(|answer| answer.json());
            assert_eq!(statuses, [200, 200], "{store}: {first} and {second}");
            let mut verdicts = [&first, &second].map(|answer| answer["verdict"].as_str());
            verdicts.sort_unstable();
            let one_of_each = [Some("duplicate"), Some("started")];
            assert_eq!(verdicts, one_of_each, "{store}: {first} and {second}");
            assert_eq!(first["run"], second["run"], "{store}");
            let id = format!("shop/{}", first["run"].as_str().unwrap());
            wanted.push((id, "WORKFLOW_EXECUTION_STATUS_COMPLETED".to_owned()));
        }
        wanted.sort();
        let mut had = Vec::new();
        within(PATIENCE, || {
            had = programs(&temporal);
            let completed = (had.iter()).filter(|(_, status)| status.ends_with("_COMPLETED"));
            completed.count() >= wanted.len()
        });
        assert_eq!(had, wanted, "{store}");
    }
}
