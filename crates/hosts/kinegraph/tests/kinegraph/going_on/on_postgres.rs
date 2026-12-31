// SPDX-License-Identifier: Apache-2.0
//! `serve` and `dev` over a store in Postgres: they take it as they start, write their runner into it, carry out the runs that it holds and go on from it, by the calls and with the answers of a store that SQLite keeps (local §6, settings §2, versions §3); and one that they cannot take is the line of its refusal, before anything listens (command line §5).
//!
//! Each case works in a schema of its own in the database that `KINEGRAPH_TEST_POSTGRES_URL` names, and is not run where the variable is not set. That database offers no encryption, so a server reaches it in development with `sslmode=disable`, and one in production, which takes no such address, reaches no store there: each version that a server in either mode serves or refuses is held in `kinegraph-store`'s own tests, through what this program calls.

use std::collections::BTreeMap;
use std::fs;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use output::{ProgramRefusal, StoreRefused, StoreUnreachable};
use postgres::{Database, Found, Pool};
use runs::{RunId, ServerRunner, Whose};
use runs_clock::SystemClock;
use serde_json::{Value, json};
use starting::CheckedGraphs;

use super::{RUNS, STEPPED, body, deployed, started};
use crate::dev_process::{DevProcess, NAMESPACE};
use crate::developing::{Developing, END, Workers, project};
use crate::migrating::on_postgres::{moves, named};
use crate::place::{Place, database, moving, row, run, said_to, stands};
use crate::ran::{ran, ran_as_written};
use crate::running::{PATIENCE, Running, posted, sent, within};
use crate::serving::on_temporal::{away, temporal_settings};
use crate::settings::PRODUCTION;
use crate::shared::folder;
use crate::starting::{refusal, refused_in, said_of};

/// How many rows each side of the join has that each step of a weighed store counts over: 700, so 490,000 pairs.
const WEIGHT: u32 = 700;

/// Returns the settings of a store in the schema of `place`, reached with no encryption, with `with`, a line, in the same table.
pub(crate) fn in_schema(place: &Database, with: &str) -> String {
    let (url, schema) = named(place);
    format!(
        "[store]\nkind = \"postgres\"\nurl = \"{url}?sslmode=disable\"\nschema = \"{schema}\"\n{with}\n"
    )
}

/// Writes `settings` as a file in the folder `at`, and returns the file's path.
fn written(at: &Path, settings: &str) -> PathBuf {
    let file = at.join("settings.toml");
    fs::write(&file, settings).unwrap();
    file
}

/// Returns the words of a start on the settings of `file`, on a port of `127.0.0.1` that the system chooses.
fn listening(file: &Path) -> [&str; 4] {
    [
        "--config",
        file.to_str().unwrap(),
        "--listen",
        "127.0.0.1:0",
    ]
}

/// Starts a server in development in the folder `at` over the store in the schema of `place`, with `with`, a line, beside the store's settings, and returns it with its address, once it says that it listens.
fn ready(at: &Path, place: &Database, with: &str) -> (Running, SocketAddr) {
    Running::ready_in(at, &listening(&written(at, &in_schema(place, with))))
}

/// Starts a server in the folder `at` on `settings`, where it is to end before it listens, and returns what it wrote and its exit.
fn refused_on(at: &Path, settings: &str) -> (Vec<Value>, String, Option<i32>) {
    refused_in(at, &listening(&written(at, settings)))
}

/// Returns the tables of runs and of releases in the schema of `place`, through a pool of connections of the test's own, on the runtime that asks them.
fn tables(place: &Database) -> (runs_postgres::Tables, releases_postgres::Tables) {
    let pool = Arc::new(Pool::new(place).unwrap());
    let runs = runs_postgres::Tables::new(Arc::clone(&pool));
    (runs, releases_postgres::Tables::new(pool))
}

/// Returns a store in a schema of its own, named for `word`, at the program's version with the thin workflow live in `shop`; or none where the tests have no database.
fn holding(word: &str) -> Option<Place> {
    let place = database(word)?;
    run(async {
        let pool = Pool::new(&place).unwrap();
        let moves = moves(&place.schema);
        let texts = moves.each_ref().map(String::as_str);
        moving(&pool, &place.schema, &texts).await.unwrap();
        deployed(&tables(&place).1).await;
    });
    Some(place)
}

/// Returns the runs that the store in the schema of `place` holds, each with the number of its record: 1 for one that is at its `started`, untaken.
pub(crate) fn numbers(place: &Database) -> BTreeMap<RunId, u64> {
    let records = place.schema.table("runs_records");
    let listing =
        format!("SELECT coalesce(string_agg(run || ' ' || number, ','), '') FROM {records}");
    let listed: String = run(async { row(&Pool::new(place).unwrap(), &listing).await.get(0) });
    (listed.split(',').filter_map(|run| run.split_once(' ')))
        .map(|(run, number)| (RunId(run.to_owned()), number.parse().unwrap()))
        .collect()
}

/// Returns the word of the runner that the store in the schema of `place` names, or none where it names none.
pub(crate) fn runner(place: &Database) -> Option<String> {
    let runners = place.schema.table("runs_runner");
    let read = format!("SELECT max(runner) FROM {runners}");
    run(async { row(&Pool::new(place).unwrap(), &read).await.get(0) })
}

/// Returns the version of the store in the schema of `place`.
///
/// # Panics
///
/// Where the schema holds no store.
fn version(place: &Database) -> u32 {
    match run(async { stands(&Pool::new(place).unwrap(), &place.schema).await }) {
        Ok(Found::Store { version }) => version,
        other => panic!("{other:?}"),
    }
}

/// Returns those of `numbers` that are past their `started`.
fn past_started(numbers: &BTreeMap<RunId, u64>) -> Vec<RunId> {
    (numbers.iter())
        .filter(|(_, number)| **number > 1)
        .map(|(run, _)| run.clone())
        .collect()
}

/// Commits `texts`, each one statement, in the database of `place`.
fn committed(place: &Database, texts: &[&str]) {
    run(async { said_to(&Pool::new(place).unwrap(), texts).await });
}

/// `dev` takes a store in Postgres, makes it, and carries a run of its project's folder to its end over it, with its workers; and keeps no store in the project's folder.
///
/// Scenario: `dev` is run over `refunds`, whose worker's program is `refunds_worker`, from the folder above it, told by its variables a store in the test's empty schema; once it is ready, a run of `refunds` is started in its space, and waited for by the start's first next action; then `dev` is told to end.
///
/// Expected behavior:
/// - the run completes, and it is the one run that the store holds;
/// - the schema holds a store at the program's version, 4, and names the local runner;
/// - after `ready`, `dev` writes `end` alone, and ends well;
/// - `refunds` holds no `.kinegraph/dev.db`.
#[test]
fn dev_carries_a_project_s_run_to_its_end_over_a_postgres_store() {
    let Some(place) = database("dev") else {
        return;
    };
    let refunds = project("going-on-postgres-dev", Workers::Refunds);
    let session = refunds.parent().unwrap().to_owned();
    let (url, schema) = named(&place);

    let (developing, ready) = Developing::ready_with(
        &refunds,
        &[
            ("KINEGRAPH_STORE_KIND", "postgres"),
            ("KINEGRAPH_STORE_URL", &format!("{url}?sslmode=disable")),
            ("KINEGRAPH_STORE_SCHEMA", &schema),
        ],
    );
    let server = ready["url"].as_str().unwrap();
    let place_of_start = ["--server", server, "--space", "dev"];
    let start = ["runs", "start", "refunds"];
    let order = ["--event", r#"{"order_id": "o1"}"#];
    let words = [&start[..], &place_of_start, &order].concat();
    let (begun, _begun_exit) = ran(&words, &session, &[]);
    let wait = begun["next_actions"][0]["command"].as_str().unwrap();
    let (waited, _waited_exit) = ran_as_written(wait, &session, &[]);
    let ended = developing.told_to_end("TERM");

    assert_eq!(waited["result"]["run"]["status"], "completed", "{waited}");
    let kept: Vec<RunId> = numbers(&place).into_keys().collect();
    let run_of_it = waited["result"]["run"]["run"].as_str().unwrap();
    assert_eq!(kept, [RunId(run_of_it.to_owned())]);
    assert_eq!(version(&place), 4);
    assert_eq!(runner(&place).as_deref(), Some("local"));
    assert_eq!(ended, (vec![END.to_owned()], Some(0)));
    assert!(!refunds.join(".kinegraph").join("dev.db").exists());
}

/// A server takes its store on one runtime and serves on another, over the one pool: a pool of one connection, which was made on the runtime that ended, gives the server's another in its place.
///
/// Scenario: a server in development, whose `store.pool` is 1, starts over a store that holds one run of the thin workflow, started and untaken; `/readyz`, which asks the store, is asked once; the server is stopped by `SIGINT` once the store holds the run past its `started`.
///
/// Expected behavior:
/// - `/readyz` is 200, at the first ask;
/// - within the tests' patience, the run is past its `started`, and the server ends;
/// - the server's log is empty: no call met a connection that had ended.
#[test]
fn a_pool_of_one_connection_that_was_made_as_the_store_was_taken_serves() {
    let Some(place) = holding("one") else {
        return;
    };
    run(async {
        let (runs, releases) = tables(&place);
        started(
            &runs,
            &releases,
            &CheckedGraphs::default(),
            &SystemClock,
            None,
        )
        .await;
    });

    let (mut running, address) = ready(&folder("going-on-postgres-one"), &place, "pool = 1");
    let readied = sent(address, "GET /readyz", "", b"");
    let stepped = within(PATIENCE, || past_started(&numbers(&place)).len() == 1);
    running.signal("INT");
    let ended = running.ended(PATIENCE);

    assert_eq!(readied.status, 200);
    assert!(stepped);
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert_eq!(running.rest().1, "");
}

/// A server stopped while it goes on with the runs of a store in Postgres loses no step that it made, and the server that starts next goes on from the store with each run that it left, and makes no step that the first made.
///
/// Scenario: the store holds [`RUNS`] runs of the thin workflow, started and untaken, and is weighed, by a trigger on runs' table of progress, which each step of a run writes once, that counts over a join of [`WEIGHT`] rows with as many, so that the first server comes through its runs long after the test's acts; a server in development starts over it and is stopped by `SIGINT` once the store holds one of them past its `started`, and the runs that it then holds past their `started` are kept as seen; once the server has ended, the runs that the store holds past their `started` are kept as taken, and the trigger is dropped, which waits for the end of the last step that the server sent the database; a second server starts over the store, and is stopped once every run is past its `started`.
///
/// Expected behavior:
/// - within the tests' patience, the store holds a run past its `started`, and the first server ends;
/// - once it has ended, the store holds at least one run past its `started`, and at least one at it, untaken;
/// - each run seen past its `started` before the stop is among those taken after it: a step seen is not lost;
/// - within the tests' patience, every run's record is past its `started`, and each is at [`STEPPED`]: none of the first server's steps lost, and none made twice;
/// - the second server ends within the tests' patience.
#[test]
fn a_server_stopped_over_a_postgres_store_loses_no_step_and_the_next_goes_on_from_it() {
    let Some(place) = holding("stopped") else {
        return;
    };
    run(async {
        let (runs, releases) = tables(&place);
        let graphs = CheckedGraphs::default();
        for _run in 0..RUNS {
            started(&runs, &releases, &graphs, &SystemClock, None).await;
        }
    });
    let [progress, weighed] = ["runs_progress", "weighed"].map(|name| place.schema.table(name));
    let weighing = [
        format!(
            "CREATE FUNCTION {weighed}() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM count(*) FROM generate_series(1, {WEIGHT}) AS one (n), generate_series(1, {WEIGHT}) AS other (n) WHERE one.n <> other.n; RETURN NULL; END $$"
        ),
        format!(
            "CREATE TRIGGER weighed AFTER INSERT OR UPDATE ON {progress} FOR EACH ROW EXECUTE FUNCTION {weighed}()"
        ),
    ];
    committed(&place, &weighing.each_ref().map(String::as_str));
    let at = folder("going-on-postgres-stopped");

    let (mut first, _address) = ready(&at, &place, "");
    let mut seen = Vec::new();
    let begun = within(PATIENCE, || {
        seen = past_started(&numbers(&place));
        !seen.is_empty()
    });
    first.signal("INT");
    let first_ended = first.ended(PATIENCE).is_some();
    let taken = past_started(&numbers(&place));
    committed(&place, &[&format!("DROP TRIGGER weighed ON {progress}")]);
    let (mut second, _address) = ready(&at, &place, "");
    let stepped = within(PATIENCE, || past_started(&numbers(&place)).len() == RUNS);
    second.signal("INT");

    assert!(begun && first_ended);
    assert!(!taken.is_empty() && taken.len() < RUNS, "{}", taken.len());
    let lost: Vec<&RunId> = seen.iter().filter(|run| !taken.contains(run)).collect();
    assert_eq!(lost, Vec::<&RunId>::new());
    assert!(stepped);
    let numbers: Vec<u64> = numbers(&place).into_values().collect();
    assert_eq!(numbers, [STEPPED; RUNS]);
    assert!(second.ended(PATIENCE).is_some());
}

/// A run that was kept while the answer of its start was lost is carried out by the server that starts next: a repeat of the start with its key is answered `duplicate`, and carries out nothing (local §2, starts §3).
///
/// Scenario: a server in development goes on over a store with the thin workflow live in `shop`; a run of it is kept in the store with the key `order-1` and handed to no runner, as a start leaves it whose commit was made while its answer was lost; the same start is asked of the server, with its key; then one with no key; once the store holds the second run past its `started`, the first is read, the server is stopped by `SIGINT`, and another starts over the store.
///
/// Expected behavior:
/// - the start with the key is answered `duplicate`, with the run that was kept;
/// - the start with none is `started`, and its run is past its `started` within the tests' patience, while the first is at its `started`, untaken;
/// - the next server takes the first past its `started` within the tests' patience;
/// - each server ends within the tests' patience.
#[test]
fn a_run_kept_while_its_answer_was_lost_waits_for_the_next_server_and_its_repeat_is_a_duplicate() {
    let Some(place) = holding("lost") else {
        return;
    };
    let at = folder("going-on-postgres-lost");
    let (mut first, address) = ready(&at, &place, "");
    let lost = run(async {
        let (runs, releases) = tables(&place);
        let graphs = CheckedGraphs::default();
        started(&runs, &releases, &graphs, &SystemClock, Some("order-1")).await
    });

    let [again, other] = [Some("order-1"), None].map(|key| {
        let asked = body(key).to_string();
        posted(address, "runs/start", "", asked.as_bytes()).json()
    });
    let other_run = RunId(other["run"].as_str().unwrap().to_owned());
    let stepped = within(PATIENCE, || numbers(&place)[&other_run] > 1);
    let left = numbers(&place)[&lost];
    first.signal("INT");
    let first_ended = first.ended(PATIENCE).is_some();
    let (mut next, _address) = ready(&at, &place, "");
    let carried = within(PATIENCE, || numbers(&place)[&lost] > 1);
    next.signal("INT");

    assert_eq!(
        (&again["verdict"], &again["run"]),
        (&json!("duplicate"), &json!(lost.0))
    );
    assert_eq!(other["verdict"], "started");
    assert!(stepped && first_ended);
    assert_eq!(left, 1);
    assert!(carried);
    assert!(next.ended(PATIENCE).is_some());
}

/// A server does not start on a store in Postgres that the other runner has served, whichever it is, and leaves the store the other's (local §1, temporal §1).
///
/// Scenario: a server of the local runner is started in development over a store that names no runner, and stopped; a server of the Temporal runner, reached where nothing listens, is started in development over that store, and over one of the version before the program's, 3, that names the local runner; and one of the local runner over a store that names the Temporal runner.
///
/// Expected behavior:
/// - the first listens, and its store names the local runner after it;
/// - each of the others writes the line of the refusal `store_refused` with `other_runner` alone, nothing on standard error, and exits 4;
/// - each store names, after it, the runner that it named, and the older one is at version 3.
#[test]
fn a_server_does_not_start_on_a_postgres_store_that_the_other_runner_has_served() {
    let (Some(local), Some(temporal), Some(older)) =
        (holding("local"), holding("temporal"), database("older"))
    else {
        return;
    };
    run(async {
        let moves = moves(&older.schema);
        let texts: Vec<&str> = moves[..3].iter().map(String::as_str).collect();
        let pool = Pool::new(&older).unwrap();
        moving(&pool, &older.schema, &texts).await.unwrap();
        for (place, runner) in [
            (&temporal, ServerRunner::Temporal),
            (&older, ServerRunner::Local),
        ] {
            let written = tables(place).0.runner_written(runner).await;
            assert_eq!(written, Ok(Whose::This));
        }
    });
    let at = folder("going-on-postgres-other");
    let unnamed = runner(&local);
    let (mut running, _address) = ready(&at, &local, "");
    running.signal("INT");
    let ended = running.ended(PATIENCE).is_some();

    let on_temporal = |place| {
        let settings = temporal_settings(&at, &in_schema(place, ""), &away(), NAMESPACE);
        refused_in(&at, &listening(&settings))
    };
    let refused = [
        on_temporal(&local),
        on_temporal(&older),
        refused_on(&at, &in_schema(&temporal, "")),
    ];

    assert!(ended);
    let other = refusal(&ProgramRefusal::StoreRefused(StoreRefused::OtherRunner));
    assert_eq!(refused, [other.clone(), other.clone(), other]);
    assert_eq!(unnamed, None);
    let named = [&local, &older, &temporal].map(|place| runner(place).unwrap());
    assert_eq!(named, ["local", "local", "temporal"]);
    assert_eq!(version(&older), 3);
}

/// A server of the Temporal runner keeps its runs in a store in Postgres, and one completes there (temporal §1).
///
/// Scenario: Temporal's development server; a server of the Temporal runner over it, in development, over a store in the test's empty schema; a workflow of its trigger alone is deployed in `shop`, and a run of it started and read until it completes; the server is then sent `SIGINT`.
///
/// Expected behavior:
/// - within the tests' patience the run completes, with the output that the document states;
/// - the store names the Temporal runner, and holds the one run;
/// - the server ends within the tests' patience, with 0.
#[test]
fn a_run_on_temporal_completes_over_a_postgres_store() {
    let Some(place) = database("carried") else {
        return;
    };
    let temporal = DevProcess::listening();
    let at = folder("going-on-postgres-temporal");
    let settings = temporal_settings(&at, &in_schema(&place, ""), &temporal.address(), NAMESPACE);
    let (mut running, address) = Running::ready_in(&at, &listening(&settings));
    let document = json!({
        "kinegraph": 1,
        "name": "said",
        "nodes": [{"id": "start", "kind": "on_start@1"}],
        "edges": [],
        "output": {"done": true},
    });
    let asked = |call: &str, body: &Value| {
        let answer = posted(address, call, "", body.to_string().as_bytes());
        (answer.status, answer.json())
    };

    let deployment = json!({"workflows": [{"document": document}], "manifests": []});
    let deployed = asked("releases/deploy", &deployment);
    let started = asked("runs/start", &json!({"workflow": "said", "event": {}})).1;
    let mut record = Value::Null;
    let completed = within(PATIENCE, || {
        record = asked("runs/read", &json!({"run": started["run"]})).1;
        record["run"]["status"] == "completed"
    });
    running.signal("INT");
    let ended = running.ended(PATIENCE);

    assert_eq!(deployed.0, 200, "{}", deployed.1);
    assert!(completed, "{record}");
    assert_eq!(record["run"]["output"], json!({"done": true}));
    let kept: Vec<RunId> = numbers(&place).into_keys().collect();
    assert_eq!(kept, [RunId(started["run"].as_str().unwrap().to_owned())]);
    assert_eq!(runner(&place).as_deref(), Some("temporal"));
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
}

/// A store in Postgres that a server cannot take is refused before it listens, by the line and the exit that `migrate` has for it (command line §5).
///
/// Scenario: a server in production is started over a store at the tests' database, which offers no encryption; and one in development over a store at a port of this machine at which nothing listens.
///
/// Expected behavior:
/// - each writes one line, its refusal, and nothing on standard error;
/// - the first is `store_refused` with `not_verified` and the host, and exits 4;
/// - the second is `store_unreachable` with what the system says and no code, and exits 7.
#[test]
fn a_postgres_store_that_a_server_cannot_take_is_refused_before_it_listens() {
    let Some(place) = database("untaken") else {
        return;
    };
    let (url, _schema) = named(&place);
    let production = fs::read_to_string(PRODUCTION).unwrap().replace(
        "kind = \"sqlite\"\ndata = \"production.db\"",
        &format!("kind = \"postgres\"\nurl = \"{url}\""),
    );
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let nothing = taken.local_addr().unwrap();
    drop(taken);
    let said = TcpStream::connect(nothing).unwrap_err();
    let nowhere = format!(
        "[store]\nkind = \"postgres\"\nurl = \"postgresql://kinegraph@{nothing}/kinegraph\"\n"
    );
    let at = folder("going-on-postgres-untaken");

    let refused = [production, nowhere].map(|settings| refused_on(&at, &settings));

    let host = place.host.clone();
    let not_verified = StoreRefused::NotVerified { host };
    let unreachable = StoreUnreachable {
        why: said.to_string(),
        sqlstate: None,
    };
    assert_eq!(
        refused,
        [
            refusal(&ProgramRefusal::StoreRefused(not_verified)),
            said_of(&ProgramRefusal::StoreUnreachable(unreachable), 7),
        ]
    );
}
