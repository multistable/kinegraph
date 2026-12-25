// SPDX-License-Identifier: Apache-2.0
//! `serve` carries the runs that its store holds, through the local runner: a server that starts goes on with each live run of the store (local §6), answers `/livez` while it does, and a stop loses nothing of what it did, so a server that starts next goes on from the store.
//!
//! Each store is development's, in a folder of the test's own, made at the program's version by `kinegraph-store`'s `migrate` with releases' move and runs', its thin workflow live in `shop`, and runs of it started by starting's `start` with a runner that carries out nothing, so that each stays at its `started`, untaken, until a server goes on with it (local §2).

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

/// How many runs a store holds where a test asks what a server answers, or how it stops, while it goes on with them: enough that a server that gave the thread to nothing else while it went on with them, or that went on with them all before it stopped, could not have answered or stopped before the last of them was taken, on a machine that is busy with others.
const MANY: usize = 1_000;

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

/// Returns development's store in the folder `at`.
fn store_in(at: &Path) -> Store {
    Store::Sqlite {
        data: at.join(".kinegraph").join("dev.db"),
    }
}

/// Returns the tables of runs and of releases of the store in the folder `at`, at the program's version: made and moved where it is missing, and opened as it stands where it is there.
fn tables(at: &Path) -> (runs_sqlite::Tables, releases_sqlite::Tables) {
    let moves = [releases_sqlite::MAKE_TABLES, runs_sqlite::MAKE_TABLES];
    let opened = store::migrate(&store_in(at), &moves, store::BUSY).unwrap();
    let runs = runs_sqlite::Tables::new(opened.further().unwrap());
    (runs, releases_sqlite::Tables::new(opened.connection))
}

/// Makes development's store in a folder of the test `name`'s own, with the thin workflow live in `shop` and `count` runs of it started there and not carried out, and returns the folder and the runs, in the reverse of the order in which the store lists its live runs, by their ids: the last that a server comes to first, where it goes on with them in that order.
fn holding(name: &str, count: usize) -> (PathBuf, Vec<RunId>) {
    let at = folder(&format!("carrying-{name}"));
    let (runs, releases) = tables(&at);
    let thin = (cases().into_iter())
        .find(|case| case.name == "thin_big")
        .unwrap();
    let document: Value = serde_json::from_str(thin.document).unwrap();
    let workflow = document["name"].as_str().unwrap();
    let deployment = Deployment {
        after: None,
        live: vec![kept(workflow, thin.document, thin.manifests)],
    };
    assert!(at_once(releases.keep(&shop(), &deployment)).unwrap().is_ok());
    let body: Start =
        serde_json::from_value(json!({"workflow": workflow, "event": thin.event})).unwrap();
    let graphs = CheckedGraphs::default();
    let mut started: Vec<RunId> = (0..count)
        .map(|_| {
            let started = start(
                &runs,
                &releases,
                &graphs,
                &Later,
                &SystemClock,
                &shop(),
                "ci-bot",
                &body,
            );
            let reply = at_once(started).unwrap().unwrap();
            assert_eq!(reply.verdict, StartVerdict::Started);
            reply.run
        })
        .collect();
    started.sort_unstable_by(|one, other| other.cmp(one));
    (at, started)
}

/// Returns the number of the record of `run` in `tables`, as the store holds it now: 1 for a run that is at its `started`, untaken.
fn number(tables: &runs_sqlite::Tables, run: &RunId) -> u64 {
    let parts = at_once(tables.parts(&shop(), run, None)).unwrap();
    parts.unwrap().unwrap().number.get()
}

/// Returns the number of the record of each of `runs` in development's store in the folder `at`, as the store holds it now.
fn numbers(at: &Path, runs: &[RunId]) -> Vec<u64> {
    let (tables, _releases) = tables(at);
    runs.iter().map(|run| number(&tables, run)).collect()
}

/// Returns whether development's store in the folder `at` holds one of `runs` at its `started`, untaken, read in their order, up to the first that is.
fn untaken(at: &Path, runs: &[RunId]) -> bool {
    let (tables, _releases) = tables(at);
    runs.iter().any(|run| number(&tables, run) == 1)
}

/// A server that starts goes on with the runs that its store holds: it takes each one's `started`, and the step that it makes is kept.
///
/// Scenario: development's store holds one run of the thin workflow, started and untaken; a server in development starts over it, and is stopped by `SIGINT` once the store holds the run's step.
///
/// Expected behavior:
/// - within the tests' patience, the run's record is written by a step: its number is past 1;
/// - the server ends within the tests' patience.
#[test]
fn a_server_that_starts_goes_on_with_the_runs_that_its_store_holds() {
    let (at, runs) = holding("one", 1);
    let (mut running, _address) = Running::ready_in(&at, &DEVELOPMENT);

    let stepped = within(PATIENCE, || numbers(&at, &runs)[0] > 1);
    running.signal("INT");

    assert!(stepped);
    assert!(running.ended(PATIENCE).is_some());
}

/// A server answers `/livez` while it goes on with the runs that its store holds: the runner gives the thread back after each thing that it does, so the server's calls are answered in between.
///
/// Scenario: development's store holds [`MANY`] runs of the thin workflow, started and untaken; a server in development starts over it, and is asked `/livez` as soon as it says that it listens; once it is answered, the store is read, from the run that the server comes to last.
///
/// Expected behavior:
/// - `/livez` is answered 200;
/// - the store still holds a run at its `started`, untaken, once the answer is read;
/// - the server ends when it is stopped.
#[test]
fn a_server_answers_livez_while_it_goes_on_with_many_runs() {
    let (at, runs) = holding("livez", MANY);
    let (mut running, address) = Running::ready_in(&at, &DEVELOPMENT);

    let answer = call(address, "GET", "/livez", b"");
    let untaken = untaken(&at, &runs);
    running.signal("INT");

    assert_eq!(answer.status, 200);
    assert!(untaken);
    assert!(running.ended(PATIENCE).is_some());
}

/// A server stopped while it goes on with the runs of its store stops without going on with the rest, and loses no step that it made: the server that starts next goes on with each run from the store, and makes no step twice.
///
/// Scenario: development's store holds [`MANY`] runs of the thin workflow, started and untaken; a server in development starts over it and is stopped by `SIGINT` as soon as it says that it listens; once it has ended, the store is read; a second server starts over the store, and is stopped once every run's record is past its `started`.
///
/// Expected behavior:
/// - the first server ends within the tests' patience, and the store then still holds a run at its `started`, untaken;
/// - within the tests' patience, every run's record is past its `started`, and each is at one number: the steps that the one server or the other made of it, none of them twice;
/// - the second server ends within the tests' patience.
#[test]
fn a_stopped_server_loses_no_step_and_the_next_takes_none_twice() {
    let (at, runs) = holding("stopped", MANY);
    let (mut first, _address) = Running::ready_in(&at, &DEVELOPMENT);
    first.signal("INT");
    let first_ended = first.ended(PATIENCE).is_some();
    let untaken = untaken(&at, &runs);

    let (mut second, _address) = Running::ready_in(&at, &DEVELOPMENT);
    let stepped = within(PATIENCE, || numbers(&at, &runs).iter().all(|number| *number > 1));
    second.signal("INT");

    assert!(first_ended);
    assert!(untaken);
    let numbers = numbers(&at, &runs);
    assert!(stepped);
    assert_eq!(numbers, vec![numbers[0]; MANY]);
    assert!(second.ended(PATIENCE).is_some());
}
