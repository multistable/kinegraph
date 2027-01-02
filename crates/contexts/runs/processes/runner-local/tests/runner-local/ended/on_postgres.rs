// SPDX-License-Identifier: Apache-2.0
//! The runner's cases over a store in Postgres, each the case over SQLite that has its name but for `_over_postgres`, whose body is written once, beside that one: J1 and J2 of local §8, the runners' suite, how many times a run calls its store, two runs that go on in turn, a run whose mounted work no runner does, and the messages that a run is sent: each verdict, and a server ended at a message's writes. One case holds what is so over Postgres alone: a message whose id is long. A server has the store through a pool of its own over the schema, and a server that starts again through another. A call of the store waits for the database there, so the test and the runtime's other tasks go on while the runner's task awaits one.
//!
//! Each case has a schema of its own, in the database that `KINEGRAPH_TEST_POSTGRES_URL` names, and says at its end what the schema holds, which a case whose servers had another store would not find there. The sessions of a server that is ended by force stay open, with no transaction in them, for as long as the server after it runs: so no case turns on when the database finds that a client is gone.

use kinegraph_runner::message_cases;
use postgres::{Database, Pool};
use runs_postgres::{make_runner_table, make_tables};

use super::after_a_hand_out::ended_after_each_hand_out;
use super::at_random::ended_at_drawn_writes;
use super::{
    calls_of_a_task_that_has_ended, ended_at_a_failure, ended_at_each_write,
    limits_that_came_while_none_ran,
};
use crate::ended::mounted::ends_with_no_runner;
use crate::kept::{Over, calls_as_the_table_says};
use crate::messages::ended::ended_at_a_message;
use crate::messages::long_id::a_longest_id_is_taken_to_the_run_s_end;
use crate::messages::verdicts::{each_verdict_is_answered, messages_of_a_run_that_has_ended};
use crate::order::two_runs_go_on_in_turn;
use crate::place::{Place, database, moving, row, run};
use crate::plants::Ending;
use crate::suite::{passes, takes_messages};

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
/// Scenario: of each of the runners' suite's five cases, a run is driven to its end once for each write that the store keeps of it and for each of the two endings: its first server ended by force at that write, before the store keeps it or after it kept it and before it is answered; and a second server, over the same schema through a pool of its own, with the first's clock, drives it on, its worker settling first each job whose settlement was not answered. The runs of all the cases go on one after another in one schema. One ending is left out: a server ended after the store kept a hand-out, before it is answered. No worker then holds the attempt, which the engine settles as failed at its first limit and not as the case says; `a_server_ended_after_a_kept_hand_out_loses_that_attempt_once_and_nothing_else_over_postgres` holds that ending.
///
/// Expected behavior:
/// - each run gives the observations and the commands, in their order, that the case says, each command once;
/// - the steps that the store keeps take the run's occurrences 1, 2, 3 and on, each once and in that order;
/// - the schema keeps the seventy runs that were started, each ended: one of each case, for the writes that the store keeps of it, one for each of the seven hand-outs, and two for each of the twenty-nine other writes.
#[test]
fn a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice_over_postgres() {
    let Some(place) = made("runner_ended") else {
        return;
    };
    let started = ended_at_each_write(&Over::Postgres(&place));
    assert_eq!((started, kept(&place)), (70, (70, 0)));
}

/// A server that is ended after a store in Postgres kept a hand-out, before it is answered, loses that attempt, once, and nothing else: the server that starts hands it to nobody, settles it as lost 90 seconds after its hand-out, and takes the run to its end (J1, J2; worker §4).
///
/// Scenario: of each of the runners' suite's five cases, the refund taking 300 seconds, a run is driven to its end once for each of the hand-outs that the store keeps of it, one of the first case and three each of the two whose refund fails: its first server is ended by force after the store kept that hand-out, before it is answered; a second server starts over the same schema, through a pool of its own, with the first's clock, a worker takes with no wait, and the clock is moved to the instant at which the task next wakes; then the second server drives the run on, its worker settling each attempt after that one as the case says of its number. The runs go on one after another in one schema.
///
/// Expected behavior:
/// - no worker holds the attempt as the first server is ended, the second server hands nothing to the worker that takes, and its task next wakes 90 seconds after the hand-out;
/// - the ended run's record holds the attempt with the worker, by its name and its build, and the instant of its hand-out, as the store kept them, and as failed with `attempt.lost` 90 seconds after that instant;
/// - the run asks for its attempts 1, 2 and on, each once: for two where the case asks for one, since another follows the lost one, and for three where the case asks for three, since the lost one counts among the three that the refund's manifest allows;
/// - the store keeps one hand-out and one settlement for each attempt, and its steps take the run's occurrences 1, 2, 3 and on, each once and in that order: the start, and the settlement of each attempt;
/// - the run ends as the case says, with the firings and the tokens that it says; but where the third attempt is the one lost, no other follows, and the run ends as that of the case whose refund fails three times, its refund failed with `attempt.lost`;
/// - the schema keeps the twelve runs that were started, each ended: one of each case, for the writes that the store keeps of it, and one for each of the seven hand-outs.
#[test]
fn a_server_ended_after_a_kept_hand_out_loses_that_attempt_once_and_nothing_else_over_postgres() {
    let Some(place) = made("runner_hand_out") else {
        return;
    };
    let started = ended_after_each_hand_out(&Over::Postgres(&place));
    assert_eq!((started, kept(&place)), (12, (12, 0)));
}

/// However often a run's server is ended over a store in Postgres, and at whatever writes, every occurrence recorded is taken once, in the order of its number, and the run's record is what it is with no server ended (J1, J2).
///
/// Scenario: of four cases that record four occurrences or five, the runners' suite's two whose refund fails and is tried again, its two waits, and two waits whose timers fire at one instant, so that two occurrences are recorded before either is taken, twelve runs each are driven to their end, one after another in one schema. The servers of each run are ended by force two to five times, each at a drawn write of it: before the store keeps the write, where two may be ended at one write, or after the store kept it and before it is answered; a new server starts each time over the schema, through a pool of its own, with the clock of the one before it, and a last one drives the run to its end, its worker settling first each job whose settlement was not answered. No server is ended after the store kept a hand-out, whose attempt would be lost. A failing draw is printed with all its endings, as it was drawn: its run may stay live in the schema, where a smaller draw would find it.
///
/// Expected behavior:
/// - of a run that no server's end stops, and of each of the drawn ones, the steps that the store keeps take the occurrences 1, 2, 3 and on, each once and in that order, and each drawn run takes as many as that one;
/// - the record of each drawn run is, whole, that of the run that no server's end stops, its number and each of its instants with it, but for the run's own id; and so are its commands, in their order;
/// - the schema keeps every run that was started, each ended: those drawn, and two of each case that nothing ends.
#[test]
fn a_server_ended_at_drawn_writes_takes_each_occurrence_once_and_in_its_order_over_postgres() {
    let Some(place) = made("runner_drawn") else {
        return;
    };
    let started = ended_at_drawn_writes(&Over::Postgres(&place));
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

/// A run that asks for the work of a mounted process fails, over a store in Postgres, with that attempt failed as `attempt.no_runner`, recorded by the step that asked for it, however its server is ended (local §3, errors §3.1; J1, J2).
///
/// Scenario: a run of a start and `pack`, of the mounted process `shop.pack@1`, is driven to its end with no server ended, and once for each write that the store keeps of it and each of the two endings: its first server ended by force at that write, before the store keeps it or after it kept it and before it is answered, and a second server over the same schema, through a pool of its own, with the first's clock. The runs go on one after another in one schema.
///
/// Expected behavior:
/// - each run is as the case over SQLite that has this one's name but for `_over_postgres` says;
/// - the schema keeps the six runs that were started, each ended.
#[test]
fn a_run_whose_mounted_work_no_runner_does_fails_however_its_server_is_ended_over_postgres() {
    let Some(place) = made("runner_mounted") else {
        return;
    };
    let started = ends_with_no_runner(&Over::Postgres(&place));
    assert_eq!((started, kept(&place)), (6, (6, 0)));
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
/// - the suite passes, at each of its clauses;
/// - the schema keeps the five runs, each ended.
#[test]
fn the_local_runner_passes_the_runners_suite_over_postgres() {
    let Some(place) = made("runner_suite") else {
        return;
    };
    passes(&Over::Postgres(&place));
    assert_eq!(kept(&place), (5, 0));
}

/// The local runner over a store in Postgres takes each message of the runners' cases as the case says (foundations §3, L13).
///
/// Scenario: each of the runners' cases of a run that is handed a message is run on a server of its own, one after another over one schema, each message handed through the local runner at its place.
///
/// Expected behavior:
/// - the suite of messages passes, at each of its clauses;
/// - the schema keeps the run of each case, each ended.
#[test]
fn the_local_runner_passes_the_runners_suite_of_messages_over_postgres() {
    let Some(place) = made("message_suite") else {
        return;
    };
    takes_messages(&Over::Postgres(&place));
    let runs = i64::try_from(message_cases().len()).unwrap();
    assert_eq!(kept(&place), (runs, 0));
}

/// A run calls each method of its store in Postgres as many times as the table says, the methods that it never calls among them.
///
/// Scenario: each of the runners' five cases is run on a server of its own, one after another over one schema, each through a pool of its own: started by starting's `start`, its jobs handed to a worker that waits a minute and settled as the case says, and the clock moved to each instant at which the runner next wakes, until the run has ended; then, once the task is idle, the wrapper's counts are read.
///
/// Expected behavior:
/// - the table's cases are the suite's, in its order;
/// - of each case, each method was called as many times as the table of `kept/calls.rs` says, with nothing added, and no method that the table does not name was called;
/// - the schema keeps the five runs, each ended.
#[test]
fn a_run_calls_its_store_as_many_times_as_the_table_says_over_postgres() {
    let Some(place) = made("runner_counted") else {
        return;
    };
    calls_as_the_table_says(&Over::Postgres(&place));
    assert_eq!(kept(&place), (5, 0));
}

/// Two runs whose occurrences are recorded at once go on one step at a time, in turn, each in the order of its occurrences, over a store in Postgres.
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

/// A message is answered, once its step is kept in Postgres, with what the machine made of it, and the record then holds it with its sender, its verdict and its payload.
///
/// Scenario: a run with a receive of any number of messages, one of one and one of two is sent ten messages in turn, by two senders, each once the one before it is answered, through a server over one schema.
///
/// Expected behavior:
/// - each is answered as the case over `SQLite` that has this one's name but for `_over_postgres` says, and so is the record that is read at each answer;
/// - the schema keeps the one run, which goes on.
#[test]
fn a_message_is_answered_with_what_the_machine_made_of_it_over_postgres() {
    let Some(place) = made("runner_verdicts") else {
        return;
    };
    each_verdict_is_answered(&Over::Postgres(&place));
    assert_eq!(kept(&place), (1, 1));
}

/// A message of a run that has ended is answered `run_ended`, and a store in Postgres keeps nothing of it, whether the run had ended before the message was recorded or ended at a step before the message's own.
///
/// Scenario: a run is sent a message, whose refund a worker is handed, and its wait's timer fires; the worker settles the refund, which ends the run, and a second message is sent before the runner's task goes on; once the run has ended, a third is sent.
///
/// Expected behavior:
/// - the settle is answered `accepted`, and the second message and the third `run_ended`;
/// - the run's record holds the first message alone;
/// - the schema keeps the one run, which has ended.
#[test]
fn a_message_of_a_run_that_has_ended_is_run_ended_over_postgres() {
    let Some(place) = made("runner_late") else {
        return;
    };
    messages_of_a_run_that_has_ended(&Over::Postgres(&place));
    assert_eq!(kept(&place), (1, 0));
}

/// A message whose server is ended at either of its two writes, before a store in Postgres keeps it or after, is taken once where it was recorded and not at all where it was not, and the same message sent to the next server is answered as that says.
///
/// Scenario: for each of the two writes, the message's record and the step that takes it, and each of the two endings, in one schema: a run's first server is ended by force there as it takes a message; a second server starts over the schema, through a pool of its own, and is sent the same message.
///
/// Expected behavior:
/// - the first sender is answered unavailable;
/// - the second is answered `admitted` where the record was not kept, and `duplicate` where it was;
/// - the record holds the message as admitted once, and the run has one refund of it;
/// - the schema keeps the four runs, each of which goes on.
#[test]
fn a_message_whose_server_is_ended_is_taken_once_over_postgres() {
    let Some(place) = made("runner_message") else {
        return;
    };
    ended_at_a_message(&Over::Postgres(&place));
    assert_eq!(kept(&place), (4, 4));
}

/// Over a store in Postgres, a message whose id is as long as one may be is taken, and its run goes on to its end: each name of what the run keeps of the message fits a row of an index (API §7.1, machine §4).
///
/// Scenario: a run of a document whose nodes and receive each have a name of 63 characters is sent a message whose id is 128 characters, each of which JSON writes in six bytes; a worker is handed the refund after the receive and settles it; then the clock is moved a minute on, to the end of the wait that the run is in.
///
/// Expected behavior:
/// - the message is answered `admitted`, and the settle `accepted`; the job holds the message's order;
/// - the run has completed, and its record holds the message, by its id, as admitted;
/// - the schema keeps the one run, which has ended.
#[test]
fn a_message_of_the_longest_id_is_taken_to_its_run_s_end_over_postgres() {
    let Some(place) = made("runner_long_id") else {
        return;
    };
    a_longest_id_is_taken_to_the_run_s_end(&Over::Postgres(&place));
    assert_eq!(kept(&place), (1, 0));
}
