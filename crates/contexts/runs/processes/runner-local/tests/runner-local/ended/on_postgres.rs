// SPDX-License-Identifier: Apache-2.0
//! The runner's cases over a store in Postgres, each the case over SQLite that has its name but for `_over_postgres`, whose body is written once, beside that one: J1 and J2 of local §8, the runners' suite, and two runs that go on in turn. A server has the store through a pool of its own over the schema, and a server that starts again through another. A call of the store waits for the database there, so the test and the runtime's other tasks go on while the runner's task awaits one.
//!
//! Each case has a schema of its own, in the database that `KINEGRAPH_TEST_POSTGRES_URL` names, and says at its end what the schema holds, which a case whose servers had another store would not find there. The sessions of a server that is ended by force stay open, with no transaction in them, for as long as the server after it runs: so no case turns on when the database finds that a client is gone.

use postgres::{Database, Pool};
use runs_postgres::{make_runner_table, make_tables};

use super::{
    calls_of_a_task_that_has_ended, ended_at_a_failure, ended_at_each_write,
    limits_that_came_while_none_ran,
};
use crate::kept::Over;
use crate::order::two_runs_go_on_in_turn;
use crate::place::{Place, database, moving, row, run};
use crate::plants::Ending;
use crate::suite::passes;

/// Returns a schema of the test's own, named for `word`, with runs' tables made in it by both of their moves; or none where the variable names no Postgres.
fn made(word: &str) -> Option<Place> {
    let place = database(word)?;
    run(async {
        let pool = Pool::new(&place).unwrap();
        let schema = &place.schema;
        let moves = [make_tables(schema), make_runner_table(schema)];
        moving(&pool, schema, &moves.each_ref().map(String::as_str))
            .await
            .unwrap();
    });
    Some(place)
}

/// Returns how many runs the schema of `database` keeps, and how many of them have not ended.
fn kept(database: &Database) -> (i64, i64) {
    let text = format!(
        "SELECT count(*), count(*) FILTER (WHERE NOT ended) FROM {}.runs_records",
        database.schema.quoted()
    );
    run(async {
        let pool = Pool::new(database).unwrap();
        let row = row(&pool, &text).await;
        (row.get(0), row.get(1))
    })
}

/// A step is whole or not there, and every occurrence recorded is taken once, in its order, however the server is ended (J1, J2), over a store in Postgres, where each server that starts finds the ended runs of the servers before it beside its own.
///
/// Scenario: of each of the runners' suite's five cases, a run is driven to its end once for each write that the store keeps of it and for each of the two endings: its first server ended by force at that write, before the store keeps it or after it kept it and before it is answered; and a second server, over the same schema through a pool of its own, with the first's clock, drives it on, its worker settling first each job whose settlement was not answered. The runs of all the cases go on one after another in one schema. One ending is left out: a server ended after the store kept a hand-out, before it is answered. No worker then holds the attempt, which the engine settles as failed at its deadline, so the run asks for an attempt that the case does not.
///
/// Expected behavior:
/// - each run gives the observations and the commands, in their order, that the case says, each command once;
/// - the steps that the store keeps take the run's occurrences 1, 2, 3 and on, each once and in that order;
/// - the schema keeps every run that was started, each ended.
#[test]
fn a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice_over_postgres() {
    let Some(place) = made("runner_ended") else {
        return;
    };
    let started = ended_at_each_write(&Over::Postgres(&place));
    assert_eq!(kept(&place), (started, 0));
}

/// A server ended at the write of a failure that the engine makes, before the store in Postgres keeps it or after, records that failure once: the next server reads the limit again where it was not kept, and does not settle again an attempt that was.
///
/// Scenario: in a schema for each ending, a run of the thin workflow with an order of more than 100 cents is started, and no worker takes; its first server is ended by force at the write of `attempt.no_worker` 60 seconds on, before the store keeps it or after; a second server starts over the schema, through a pool of its own, with the first's clock.
///
/// Expected behavior:
/// - of each ending, the run's occurrences hold `attempt.no_worker` once, recorded 60 seconds on;
/// - each schema keeps the one run, which goes on.
#[test]
fn a_server_ended_at_the_write_of_a_failure_that_the_engine_makes_records_it_once_over_postgres() {
    for ending in [Ending::Before, Ending::After] {
        let Some(place) = made("runner_failure") else {
            return;
        };
        ended_at_a_failure(&Over::Postgres(&place), ending);
        assert_eq!(kept(&place), (1, 1), "{ending:?}");
    }
}

/// A server that starts over a store in Postgres settles as failed each attempt whose limit came while no server ran, each with the failure of the limit that it passed first, recorded with the clock of the server that starts (local §6).
///
/// Scenario: on a first server, the thin workflow's refund taking 120 seconds, three runs with an order of more than 100 cents are started: the first's attempt handed out at once, the second's handed out at once and beaten 60 seconds on, and the third started then and never handed out. The first server is gone, its runtime with it, and a second starts an hour on over the schema, through a pool of its own.
///
/// Expected behavior:
/// - the first run's occurrences hold `attempt.lost`, the second's `attempt.timed_out`, and the third's `attempt.no_worker`, each recorded an hour on;
/// - the schema keeps the three runs, each of which goes on.
#[test]
fn a_server_that_starts_settles_each_attempt_whose_limit_came_while_none_ran_over_postgres() {
    let Some(place) = made("runner_limits") else {
        return;
    };
    limits_that_came_while_none_ran(&Over::Postgres(&place));
    assert_eq!(kept(&place), (3, 3));
}

/// A worker's `take`, `beat` and `settle` of a server over a store in Postgres whose task has ended are each answered unavailable, and so are a `beat` and a `settle` asked before it ended that it did not answer: no task answers them, and a server that starts may.
///
/// Scenario: a run of the thin workflow with an order of more than 100 cents is started and its attempt handed out; the worker beats the attempt and settles it with the refund's result, and before the task answers either, it is ended by force; then the worker takes, beats the attempt and settles it again.
///
/// Expected behavior:
/// - the beat and the settle asked before the task ended are each answered unavailable;
/// - the take, the beat and the settle asked after it ended are each answered unavailable;
/// - the schema keeps the one run, which goes on.
#[test]
fn a_worker_s_calls_of_a_task_that_has_ended_are_unavailable_over_postgres() {
    let Some(place) = made("runner_calls") else {
        return;
    };
    calls_of_a_task_that_has_ended(&Over::Postgres(&place));
    assert_eq!(kept(&place), (1, 1));
}

/// The local runner over a store in Postgres gives each of the runners' cases as the case says: its observations, and its commands in their order (foundations §3, L13).
///
/// Scenario: each of the runners' five cases is run on a server of its own, one after another over one schema: started by starting's `start`, its jobs handed to a worker that waits a minute and settled as the case says, and the clock moved to each instant at which the runner next wakes; the commands are those of each step that the tables kept, and the finish of the step that ended the run.
///
/// Expected behavior:
/// - the suite passes, at both its clauses;
/// - the schema keeps the five runs, each ended.
#[test]
fn the_local_runner_passes_the_runners_suite_over_postgres() {
    let Some(place) = made("runner_suite") else {
        return;
    };
    passes(&Over::Postgres(&place));
    assert_eq!(kept(&place), (5, 0));
}

/// Two runs whose occurrences are recorded at once go on one step at a time, in turn, each in the order of its occurrences, over a store in Postgres, which gives the timers of both in the order of their instants.
///
/// Scenario: two runs of the two waits are started, and each is stepped once; then the clock is moved a minute on, so that both timers of each come at once, and the runner is asked twice to carry out the run stepped first, before the task records the four firings, in the order of their instants.
///
/// Expected behavior:
/// - the steps that the tables keep take, in their order, one run's `started`, the other's, the one run's second occurrence, the other's, the one run's third and the other's: a run's next step waits behind the other run's;
/// - the schema keeps the two runs, each of which goes on.
#[test]
fn two_runs_whose_occurrences_come_at_once_go_on_in_turn_over_postgres() {
    let Some(place) = made("runner_in_turn") else {
        return;
    };
    two_runs_go_on_in_turn(&Over::Postgres(&place));
    assert_eq!(kept(&place), (2, 2));
}
