// SPDX-License-Identifier: Apache-2.0
//! `serve` goes on from its store, through the local runner: a server that starts goes on with each live run that the store holds (local §6), answers `/livez` while it does, and a server stopped while it goes on loses no step that it made, so that the next goes on from the store.
//!
//! Each store is development's, in a folder of the test's own, made at the program's version by `kinegraph-store`'s `migrate` with the program's four moves, its thin workflow live in `shop` with a `timeout_seconds` of a day on its `refund`, and runs of it started by starting's `start` with a runner that carries out nothing, so that each stays at its `started`, untaken, until a server goes on with it (local §2).
//!
//! A store in Postgres is gone on from in `on_postgres`, beside this file.
//!
//! Where a test acts while a server goes on with [`RUNS`] runs, the store is *weighed*: a trigger on runs' table of progress, which each step of a run writes once, counts over a table of [`WEIGHT`] rows joined to itself, so that each step costs the server a known lot of work on any machine, and the test's acts come long before the server is through its runs, with no clock in what it asserts.

pub(crate) mod on_postgres;

use std::future::{Future, ready};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use access::Space;
use at_once::at_once;
use kept_deployments::{Deployment, KeptDeployments};
use kept_live_runs::KeptLiveRuns as _;
use kept_runs::KeptRuns;
use runner::{Clock, NotAnswered, Runner, Unavailable};
use runs::{
    AttemptKey, Instant, Message, MessageReply, RunId, Settled, Settlement, Start, StartVerdict,
};
use runs_clock::SystemClock;
use serde_json::{Value, json};
use settings::Store;
use starting::{CheckedGraphs, start};

use crate::kept_texts::kept;
use crate::running::{DEVELOPMENT, PATIENCE, Running, call, posted, take, thin, thin_big, within};
use crate::serving::completed;
use crate::shared::folder;

/// How many runs a weighed store holds.
const RUNS: usize = 40;

/// The number of the record of a run of the thin workflow once its first step is kept: 1 at its start, and 2 once its first step makes it `running` and opens its attempt, which no worker is handed here (record §1). No limit of that attempt comes before a test ends, since the tests deploy the thin workflow with a `timeout_seconds` of [`A_DAY`](crate::running::A_DAY) on its `refund`: its document states none, so an attempt that no worker is handed would fail after 60 seconds (document §2), and a server that starts settles the limits that came, which writes the run's third record.
const STEPPED: u64 = 2;

/// How many rows the table holds whose join to itself each step of a weighed store counts over: 2,000, so 4,000,000 pairs.
const WEIGHT: u32 = 2_000;

/// A runner that carries out nothing and hands no run a message: each run that a test starts stays at its `started`, untaken, until a server goes on with it.
struct Later;

impl Runner for Later {
    fn carry_out(
        &self,
        _space: &Space,
        _run: &RunId,
    ) -> impl Future<Output = Result<(), Unavailable>> + Send {
        ready(Ok(()))
    }

    fn message(
        &self,
        _space: &Space,
        _run: &RunId,
        _message: Message,
    ) -> impl Future<Output = Result<MessageReply, NotAnswered>> + Send {
        ready(Err(NotAnswered::Unavailable))
    }
}

/// A clock that shows one instant, whenever it is read: that of a start that was taken then.
struct At(Instant);

impl Clock for At {
    fn now(&self) -> Instant {
        self.0
    }

    fn until(&self, _at: Instant) -> impl Future<Output = ()> + Send {
        ready(())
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
    let moves = [
        releases_sqlite::MAKE_TABLES,
        runs_sqlite::MAKE_TABLES,
        runs_sqlite::MAKE_RUNNER_TABLE,
        releases_sqlite::KEEP_DEPLOYMENTS,
    ];
    store::migrate(&store, &moves, store::BUSY).unwrap()
}

/// Returns the tables of runs and of releases of development's store in the folder `at`.
fn tables(at: &Path) -> (runs_sqlite::Tables, releases_sqlite::Tables) {
    let opened = opened(at);
    let runs = runs_sqlite::Tables::new(opened.further().unwrap());
    (runs, releases_sqlite::Tables::new(opened.connection))
}

/// Makes development's store in a folder of the test `name`'s own, with the thin workflow live in `shop`, its `refund` stating a `timeout_seconds` of [`A_DAY`](crate::running::A_DAY), and `count` runs of it started there and not carried out, and returns the folder, runs' tables there, through which the test reads the store with no write lock, and the runs, in the reverse of the order in which the store lists its live runs, by their ids: the last that a server comes to first, where it goes on with them in that order.
fn holding(name: &str, count: usize) -> (PathBuf, runs_sqlite::Tables, Vec<RunId>) {
    let at = folder(&format!("going-on-{name}"));
    let (runs, releases) = tables(&at);
    at_once(deployed(&releases)).unwrap();
    let graphs = CheckedGraphs::default();
    let mut started: Vec<RunId> = (0..count)
        .map(|_| at_once(started(&runs, &releases, &graphs, &SystemClock, None)).unwrap())
        .collect();
    started.sort_unstable_by(|one, other| other.cmp(one));
    (at, runs, started)
}

/// Deploys the thin workflow in `shop` through `releases`, its `refund` stating a `timeout_seconds` of [`A_DAY`](crate::running::A_DAY).
async fn deployed(releases: &impl KeptDeployments) {
    let case = thin_big();
    let document = thin(&json!({}));
    let text = serde_json::to_string(&document).unwrap();
    let workflow = document["name"].as_str().unwrap();
    let deployment = Deployment {
        after: None,
        made_by: "dev".to_owned(),
        made_at: "2026-12-27T09:30:00Z".parse().unwrap(),
        prune: false,
        labels: runs::Labels::default(),
        evidence: None,
        live: vec![kept(workflow, &text, case.manifests)],
        changes: Vec::new(),
    };
    assert!(releases.keep(&shop(), &deployment).await.is_ok());
}

/// Returns the body of a start of the thin workflow, with an order of 500 cents, and with `key` where one is given.
fn body(key: Option<&str>) -> Value {
    let mut body = json!({"workflow": "thin", "event": thin_big().event});
    if let Some(key) = key {
        body["key"] = json!(key);
    }
    body
}

/// Starts a run of the thin workflow in `shop` through `runs` and `releases`, at the instant that `clock` shows, with `key` where one is given, and carries out nothing of it; returns its id.
async fn started(
    runs: &impl KeptRuns,
    releases: &impl KeptDeployments,
    graphs: &CheckedGraphs,
    clock: &impl Clock,
    key: Option<&str>,
) -> RunId {
    let body: Start = serde_json::from_value(body(key)).unwrap();
    let shop = shop();
    let started = start(
        runs, releases, graphs, &Later, clock, &shop, "ci-bot", &body,
    );
    let reply = started.await.unwrap();
    assert_eq!(reply.verdict, StartVerdict::Started);
    reply.run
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

/// A run whose first step is kept more than a minute after its start is said so in one line of the server's log, at `warn`, with the run, its space and the seconds, and nothing else of it; nothing is said of a run whose first step is not late, nor of a run's later step, however late it takes what was recorded (local §6).
///
/// Scenario: development's store holds a run of the thin workflow that was started two minutes before the system's instant, and one that was started at it, each untaken; a server in development starts over it, the job of each run is taken once the store holds both past their `started`, and the server is stopped by `SIGINT`; the first run's job is settled in the store, two minutes before the system's instant, and a second server starts over it, and is stopped once that run has completed.
///
/// Expected behavior:
/// - within the tests' patience, the store holds both runs past their `started`, the first run completes under the second server, and each server ends;
/// - the first server's log is one line, at `warn`, that names the first run and its space and gives whole seconds, at least the 120 before its server started, and no more than from the run's start to the line's own instant;
/// - the second server's log is empty.
#[test]
fn a_first_step_more_than_a_minute_after_its_start_is_said_once_at_warn() {
    let (at, tables, runs) = holding("late", 1);
    let now = Duration::from_millis(SystemClock.now().unix_milliseconds());
    let before = Instant::of(SystemTime::UNIX_EPOCH + now - Duration::from_mins(2));
    let (_runs, releases) = self::tables(&at);
    let (graphs, clock) = (CheckedGraphs::default(), At(before));
    let late = at_once(started(&tables, &releases, &graphs, &clock, None)).unwrap();
    let runs = [late.clone(), runs[0].clone()];

    let (mut first, address) = Running::ready_in(&at, &DEVELOPMENT);
    let stepped = within(PATIENCE, || all_taken(&tables, &runs));
    let taken = runs.each_ref().map(|_| {
        let taken = posted(address, "runs/take", "", take(5).to_string().as_bytes());
        taken.json()["jobs"].as_array().unwrap().len()
    });
    first.signal("INT");
    let first_ended = first.ended(PATIENCE).is_some();
    let attempt = "SELECT key FROM runs_attempts WHERE run = ?1";
    let connection = opened(&at).connection;
    let key = connection.query_row(attempt, [&late.0], |row| row.get(0));
    let receipt = Settled::Given(Settlement::Result(json!({"refund_id": "r1"})));
    let key = AttemptKey(key.unwrap());
    let settled = at_once(tables.record_settled(&shop(), &late, &key, &receipt, before));
    assert!(settled.unwrap().is_ok());
    let (mut second, address) = Running::ready_in(&at, &DEVELOPMENT);
    let (completed, record) = completed(address, &json!(late.0));
    second.signal("INT");

    assert!(stepped && first_ended);
    assert_eq!(taken, [1, 1]);
    assert!(completed, "{record}");
    assert!(second.ended(PATIENCE).is_some());
    let line: Value = serde_json::from_str(&first.rest().1).unwrap();
    let text = line["text"].as_str().unwrap();
    let head = format!("the run {} of the space shop took its first step ", late.0);
    let seconds: u64 = (text.strip_prefix(&head))
        .and_then(|rest| rest.strip_suffix(" seconds after its start"))
        .unwrap()
        .parse()
        .unwrap();
    let said: Instant = line["at"].as_str().unwrap().parse().unwrap();
    let most = (said.unix_milliseconds() - before.unix_milliseconds()) / 1_000;
    assert_eq!(line["level"], "warn", "{line}");
    assert!((120..=most).contains(&seconds), "{seconds} of {most}");
    assert_eq!(second.rest().1, "");
}
