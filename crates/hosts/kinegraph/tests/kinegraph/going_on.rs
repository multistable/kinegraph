// SPDX-License-Identifier: Apache-2.0
//! `serve` goes on from its store, through the local runner: a server that starts goes on with each live run that the store holds (local §6), answers `/livez` while it does, and a server stopped while it goes on loses no step that it made, so that the next goes on from the store.
//!
//! Each store is development's, in a folder of the test's own, made at the program's version by `kinegraph-store`'s `migrate` with releases' move and runs', its thin workflow live in `shop` with a `timeout_seconds` of a day on its `refund`, and runs of it started by starting's `start` with a runner that carries out nothing, so that each stays at its `started`, untaken, until a server goes on with it (local §2).
//!
//! Where a test acts while a server goes on with [`RUNS`] runs, the store is *weighed*: a trigger on runs' table of progress, which each step of a run writes once, counts over a table of [`WEIGHT`] rows joined to itself, so that each step costs the server a known lot of work on any machine, and the test's acts come long before the server is through its runs, with no clock in what it asserts.

use std::future::{Future, ready};
use std::path::{Path, PathBuf};

use access::Space;
use at_once::at_once;
use kept_deployments::{Deployment, KeptDeployments as _};
use kept_runs::KeptRuns as _;
use runner::{Runner, Unavailable, cases};
use runs::{RunId, Start, StartVerdict};
use runs_clock::SystemClock;
use serde_json::{Value, json};
use settings::Store;
use starting::{CheckedGraphs, start};

use crate::kept_texts::kept;
use crate::running::{PATIENCE, Running, call, within};
use crate::shared::folder;

/// The words of a start in development on a port of `127.0.0.1` that the system chooses.
const DEVELOPMENT: [&str; 2] = ["--listen", "127.0.0.1:0"];

/// How many runs a weighed store holds.
const RUNS: usize = 40;

/// The number of the record of a run of the thin workflow once its first step is kept: 1 at its start, and 2 once its first step makes it `running` and opens its attempt, which no worker is handed here (record §1). No limit of that attempt comes before a test ends, since the tests deploy the thin workflow with a `timeout_seconds` of [`A_DAY`] on its `refund`: its document states none, so an attempt that no worker is handed would fail after 60 seconds (document §2), and a server that starts settles the limits that came, which writes the run's third record.
const STEPPED: u64 = 2;

/// The `timeout_seconds` that the tests' thin workflow states on its `refund`: a day.
const A_DAY: u32 = 86_400;

/// How many rows the table holds whose join to itself each step of a weighed store counts over: 2,000, so 4,000,000 pairs.
const WEIGHT: u32 = 2_000;

/// A runner that carries out nothing: each run that a test starts stays at its `started`, untaken, until a server goes on with it.
struct Later;

impl Runner for Later {
    fn carry_out(
        &self,
        _space: &Space,
        _run: &RunId,
    ) -> impl Future<Output = Result<(), Unavailable>> + Send {
        ready(Ok(()))
    }
}

/// Returns the space in which the tests' workflow is live.
fn shop() -> Space {
    "shop".parse().unwrap()
}

/// Returns development's store in the folder `at`, at the program's version: made and moved where it is missing, and opened as it stands where it is there.
fn opened(at: &Path) -> store::Opened {
    let store = Store::Sqlite {
        data: at.join(".kinegraph").join("dev.db"),
    };
    let moves = [releases_sqlite::MAKE_TABLES, runs_sqlite::MAKE_TABLES];
    store::migrate(&store, &moves, store::BUSY).unwrap()
}

/// Returns the tables of runs and of releases of development's store in the folder `at`.
fn tables(at: &Path) -> (runs_sqlite::Tables, releases_sqlite::Tables) {
    let opened = opened(at);
    let runs = runs_sqlite::Tables::new(opened.further().unwrap());
    (runs, releases_sqlite::Tables::new(opened.connection))
}

/// Makes development's store in a folder of the test `name`'s own, with the thin workflow live in `shop`, its `refund` stating a `timeout_seconds` of [`A_DAY`], and `count` runs of it started there and not carried out, and returns the folder, runs' tables there, through which the test reads the store with no write lock, and the runs, in the reverse of the order in which the store lists its live runs, by their ids: the last that a server comes to first, where it goes on with them in that order.
fn holding(name: &str, count: usize) -> (PathBuf, runs_sqlite::Tables, Vec<RunId>) {
    let at = folder(&format!("going-on-{name}"));
    let (runs, releases) = tables(&at);
    let thin = (cases().into_iter())
        .find(|case| case.name == "thin_big")
        .unwrap();
    let mut document: Value = serde_json::from_str(thin.document).unwrap();
    let nodes = document["nodes"].as_array_mut().unwrap();
    let refund = (nodes.iter_mut()).find(|node| node["id"] == "refund");
    refund.unwrap()["timeout_seconds"] = json!(A_DAY);
    let text = serde_json::to_string(&document).unwrap();
    let workflow = document["name"].as_str().unwrap();
    let deployment = Deployment {
        after: None,
        live: vec![kept(workflow, &text, thin.manifests)],
    };
    let kept = at_once(releases.keep(&shop(), &deployment)).unwrap();
    assert!(kept.is_ok());
    let event = json!({"workflow": workflow, "event": thin.event});
    let body: Start = serde_json::from_value(event).unwrap();
    let graphs = CheckedGraphs::default();
    let shop = shop();
    let mut started: Vec<RunId> = (0..count)
        .map(|_| {
            let started = start(
                &runs,
                &releases,
                &graphs,
                &Later,
                &SystemClock,
                &shop,
                "ci-bot",
                &body,
            );
            let reply = at_once(started).unwrap().unwrap();
            assert_eq!(reply.verdict, StartVerdict::Started);
            reply.run
        })
        .collect();
    started.sort_unstable_by(|one, other| other.cmp(one));
    (at, runs, started)
}

/// Weighs development's store in the folder `at`, as the module's head says: a table of [`WEIGHT`] rows, and a trigger on each write of runs' table of progress that counts over that table joined to itself. SQLite takes no `WITH` inside a trigger, so the rows are written here, once.
fn weigh(at: &Path) {
    let weighing = format!(
        "CREATE TABLE weight (n INTEGER NOT NULL) STRICT;
         WITH RECURSIVE counted (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM counted WHERE n < {WEIGHT})
         INSERT INTO weight SELECT n FROM counted;
         CREATE TRIGGER weighed_insert AFTER INSERT ON runs_progress BEGIN
             SELECT count(*) FROM weight AS one, weight AS other WHERE one.n <> other.n;
         END;
         CREATE TRIGGER weighed_update AFTER UPDATE ON runs_progress BEGIN
             SELECT count(*) FROM weight AS one, weight AS other WHERE one.n <> other.n;
         END;"
    );
    opened(at).connection.execute_batch(&weighing).unwrap();
}

/// Takes the weight off development's store in the folder `at`: its two triggers.
fn unweigh(at: &Path) {
    let unweighing = "DROP TRIGGER weighed_insert; DROP TRIGGER weighed_update;";
    opened(at).connection.execute_batch(unweighing).unwrap();
}

/// Returns the number of the record of `run` in `tables`, as the store holds it now: 1 for a run that is at its `started`, untaken.
fn number(tables: &runs_sqlite::Tables, run: &RunId) -> u64 {
    let parts = at_once(tables.parts(&shop(), run, None)).unwrap();
    parts.unwrap().unwrap().number.get()
}

/// Returns whether `tables` hold each of `runs` past its `started`.
fn all_taken(tables: &runs_sqlite::Tables, runs: &[RunId]) -> bool {
    runs.iter().all(|run| number(tables, run) > 1)
}

/// Returns whether `tables` hold one of `runs` past its `started`.
fn one_taken(tables: &runs_sqlite::Tables, runs: &[RunId]) -> bool {
    runs.iter().any(|run| number(tables, run) > 1)
}

/// Returns those of `runs` that `tables` hold past their `started`.
fn past_started(tables: &runs_sqlite::Tables, runs: &[RunId]) -> Vec<RunId> {
    (runs.iter())
        .filter(|run| number(tables, run) > 1)
        .cloned()
        .collect()
}

/// Returns whether `tables` hold one of `runs` at its `started`, untaken, read in their order, up to the first that is.
fn untaken(tables: &runs_sqlite::Tables, runs: &[RunId]) -> bool {
    runs.iter().any(|run| number(tables, run) == 1)
}

/// A server that starts goes on with the runs that its store holds: it takes each one's `started`, and the step that it makes is kept.
///
/// Scenario: development's store holds one run of the thin workflow, started and untaken; a server in development starts over it, and is stopped by `SIGINT` once the store holds the run past its `started`.
///
/// Expected behavior:
/// - within the tests' patience, the run's record is written by a step: its number is past 1;
/// - the server ends within the tests' patience.
#[test]
fn a_server_that_starts_goes_on_with_the_runs_that_its_store_holds() {
    let (at, tables, runs) = holding("one", 1);
    let (mut running, _address) = Running::ready_in(&at, &DEVELOPMENT);

    let stepped = within(PATIENCE, || all_taken(&tables, &runs));
    running.signal("INT");

    assert!(stepped);
    assert!(running.ended(PATIENCE).is_some());
}

/// A server answers `/livez` while it goes on with the runs that its store holds: the runner gives the thread back after each thing that it does, so the server's calls are answered in between.
///
/// Scenario: development's store holds [`RUNS`] runs of the thin workflow, started and untaken, and is weighed; a server in development starts over it, and is asked `/livez` as soon as the store holds one of them past its `started`; once it is answered, the store is read, from the run that the server comes to last.
///
/// Expected behavior:
/// - within the tests' patience, the store holds a run past its `started`;
/// - `/livez` is answered 200;
/// - the store still holds a run at its `started`, untaken, once the answer is read;
/// - the server ends when it is stopped.
#[test]
fn a_server_answers_livez_while_it_goes_on_with_many_runs() {
    let (at, tables, runs) = holding("livez", RUNS);
    weigh(&at);
    let (mut running, address) = Running::ready_in(&at, &DEVELOPMENT);
    let begun = within(PATIENCE, || one_taken(&tables, &runs));

    let answer = call(address, "GET", "/livez", b"");
    let untaken = untaken(&tables, &runs);
    running.signal("INT");

    assert!(begun);
    assert_eq!(answer.status, 200);
    assert!(untaken);
    assert!(running.ended(PATIENCE).is_some());
}

/// A server stopped while it goes on with the runs of its store loses no step that it made, and the server that starts next goes on from the store with each run that it left, and makes no step that the first made.
///
/// Scenario: development's store holds [`RUNS`] runs of the thin workflow, started and untaken, and is weighed; a server in development starts over it and is stopped by `SIGINT` once the store holds one of them past its `started`, and the runs that it then holds past their `started` are kept as seen; once the server has ended, the runs that the store holds past their `started` are kept as taken, and the store's weight is taken off; a second server starts over the store, and is stopped once every run is past its `started`.
///
/// Expected behavior:
/// - within the tests' patience, the store holds a run past its `started`, and the first server ends;
/// - once it has ended, the store holds at least one run past its `started`, and at least one at it, untaken;
/// - each run seen past its `started` before the stop is among those taken after it: a step seen is not lost;
/// - within the tests' patience, every run's record is past its `started`, and each is at [`STEPPED`], the number of a run of the thin workflow once its first step is kept: none of the first server's steps lost, and none made twice;
/// - the second server ends within the tests' patience.
#[test]
fn a_stopped_server_loses_no_step_and_the_next_goes_on_from_the_store() {
    let (at, tables, runs) = holding("stopped", RUNS);
    weigh(&at);
    let (mut first, _address) = Running::ready_in(&at, &DEVELOPMENT);
    let mut seen = Vec::new();
    let begun = within(PATIENCE, || {
        seen = past_started(&tables, &runs);
        !seen.is_empty()
    });
    first.signal("INT");
    let first_ended = first.ended(PATIENCE).is_some();
    let taken = past_started(&tables, &runs);
    let untaken = untaken(&tables, &runs);
    unweigh(&at);

    let (mut second, _address) = Running::ready_in(&at, &DEVELOPMENT);
    let stepped = within(PATIENCE, || all_taken(&tables, &runs));
    second.signal("INT");

    assert!(begun && first_ended);
    assert!(!taken.is_empty() && untaken, "{} taken", taken.len());
    let lost: Vec<&RunId> = seen.iter().filter(|run| !taken.contains(run)).collect();
    assert_eq!(lost, Vec::<&RunId>::new());
    assert!(stepped);
    let numbers: Vec<u64> = runs.iter().map(|run| number(&tables, run)).collect();
    assert_eq!(numbers, [STEPPED; RUNS]);
    assert!(second.ended(PATIENCE).is_some());
}
