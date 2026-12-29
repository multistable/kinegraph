// SPDX-License-Identifier: Apache-2.0
//! The store's runner: the move that makes its table writes `local` into a store that keeps a run and nothing into one that keeps none; a server's runner is written where none is and read back as one step, so that the first written is the store's, and every other runner, and every word that the build does not know, is another's; and a server reads whose a store is at any version, writing nothing. What the database meets is said as the fault that it is.

use std::sync::Arc;

use kept_runs::KeptRuns;
use kinegraph_runs_postgres::{Tables, runner_read};
use postgres::{Fault, Pool};
use runs::{ServerRunner, Whose};

use crate::made::{shop, start, write};
use crate::place::{Place, both, database, moving, run};
use crate::store::{moves, passed_over, placed, planted, run_of, store, texts};
use crate::waiting::{committed, standing, waited_on};

/// Returns the words of the store's runner that the schema of `place` holds.
async fn words(place: &Place, pool: &Pool) -> Vec<String> {
    texts(place, pool, "SELECT runner FROM @runs_runner").await
}

/// Returns whose the store in the schema of `place` is as a server of each runner reads it, the local runner first.
async fn read_by_both(place: &Place, pool: &Pool) -> [Result<Option<Whose>, Fault>; 2] {
    let mut read = ServerRunner::ALL.map(|_| Ok(None));
    for (read, runner) in read.iter_mut().zip(ServerRunner::ALL) {
        let connection = pool.take().await.unwrap();
        *read = (runner_read(connection, &place.schema, runner).await).map(|(_, whose)| whose);
    }
    read
}

/// Makes the first `count` of runs' moves in the schema of `place`, and returns a pool of its connections and the adapter over it.
async fn moved(place: &Place, count: usize) -> (Arc<Pool>, Tables) {
    let pool = Arc::new(Pool::new(place).unwrap());
    let moves = moves(&place.schema);
    let moves: Vec<_> = moves.iter().take(count).map(String::as_str).collect();
    moving(&pool, &place.schema, &moves).await.unwrap();
    (Arc::clone(&pool), Tables::new(pool))
}

/// A store that keeps a run as the runner's table is made, ended or not, is the local runner's, and one that keeps none holds no runner until a server writes its own.
///
/// Scenario: in three schemas, runs' first move alone is made; one keeps the live run `a`, one the run `a`, ended by a write, and one keeps nothing; each is moved by runs' two moves, and a server whose runner is Temporal writes its runner into each.
///
/// Expected behavior:
/// - each of the first two holds `local` once it is moved, the server finds it another's, and it still holds `local`;
/// - the third holds no runner once it is moved, the server finds it its own runner's, and it holds `temporal`.
#[test]
fn a_store_moved_with_a_run_in_it_is_the_local_runner_s() {
    let ending = {
        let mut ending = write(2, vec![]);
        ending.ends = true;
        ending
    };
    for (kept, ended, before, whose, after) in [
        (Some("a"), None, vec!["local"], Whose::Other, "local"),
        (
            Some("a"),
            Some(&ending),
            vec!["local"],
            Whose::Other,
            "local",
        ),
        (None, None, vec![], Whose::This, "temporal"),
    ] {
        let Some(place) = database("runner_moved") else {
            return;
        };
        run(async {
            let (_, tables) = moved(&place, 1).await;
            if let Some(run) = kept {
                tables.start(&shop(), &start(run, None)).await.unwrap();
            }
            if let Some(ending) = ended {
                let written = tables.write(&shop(), &run_of("a"), ending).await;
                assert_eq!(written, Ok(()));
            }

            let (pool, tables) = moved(&place, 2).await;
            let held = words(&place, &pool).await;
            let found = tables.runner_written(ServerRunner::Temporal).await;

            assert_eq!((held, found), (own(&before), Ok(whose)));
            assert_eq!(words(&place, &pool).await, [after]);
        });
    }
}

/// Returns `words` as texts of their own.
fn own(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// The first runner written is the store's, and stays so; a word that the build does not know is another runner's, and is not changed.
///
/// Scenario: in a schema that holds no runner, a server whose runner is local writes it, then another such server, then a server whose runner is Temporal; then, in place of the word, another tool writes `nomad`, and the empty word, and a server whose runner is local writes its runner after each.
///
/// Expected behavior:
/// - the two whose runner is local find the store their own runner's, and the one whose runner is Temporal finds it another's, and it holds `local`;
/// - under each word that the build does not know, the server finds it another runner's, and it still holds the word.
#[test]
fn the_first_runner_written_is_the_store_s_and_a_second_is_the_other() {
    let Some(place) = database("runner_first") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let mut found = Vec::new();
        for runner in [
            ServerRunner::Local,
            ServerRunner::Local,
            ServerRunner::Temporal,
        ] {
            found.push(tables.runner_written(runner).await);
        }

        assert_eq!(found, [Ok(Whose::This), Ok(Whose::This), Ok(Whose::Other)]);
        assert_eq!(words(&place, &pool).await, ["local"]);

        for word in ["nomad", ""] {
            let written = format!("UPDATE @runs_runner SET runner = '{word}'");
            planted(&place, &pool, &[&written]).await;
            let found = tables.runner_written(ServerRunner::Local).await;
            assert_eq!(found, Ok(Whose::Other), "{word}");
            assert_eq!(words(&place, &pool).await, [word]);
        }
    });
}

/// Of two servers of two runners that write their runners into one store at once, one is written, and both agree on whose the store is.
///
/// Scenario: in a schema that holds no runner, a transaction of another's holds the table of the runner so that it is read and not written; a server of each runner writes its own, through two connections of one pool; once both wait to write the row, the table is let go.
///
/// Expected behavior:
/// - one finds the store its own runner's and the other finds it another's;
/// - the store holds the runner of the one that found it its own.
#[test]
fn of_two_runners_written_at_once_one_is_written_and_both_agree() {
    let Some(place) = database("runner_at_once") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let apart = Pool::new(&place).unwrap();
        let locked = placed(&place, "LOCK TABLE @runs_runner IN SHARE MODE");
        let holder = standing(&apart, &[&locked]).await;

        let (found, let_go) = both(
            Box::pin(both(
                Box::pin(tables.runner_written(ServerRunner::Local)),
                Box::pin(tables.runner_written(ServerRunner::Temporal)),
            )),
            Box::pin(async { committed(waited_on(holder, 2).await, &[]).await }),
        )
        .await;

        assert_eq!(let_go, Ok(()));
        let written = match found {
            (Ok(Whose::This), Ok(Whose::Other)) => "local",
            (Ok(Whose::Other), Ok(Whose::This)) => "temporal",
            both => panic!("{both:?}"),
        };
        assert_eq!(words(&place, &pool).await, [written]);
    });
}

/// A store names the runner written in it, ahead of a run that it keeps, and, where none is, it is the local runner's where it keeps a run, at any version, and nobody's where it keeps none; the reading writes nothing.
///
/// Scenario: a server of each runner reads the store's runner of: a schema that is not there; an empty one; one that runs' first move alone has reached, without a run and with one; one that both moves have reached, without a run and with one that was kept after the runner's table was made, as a start committed beside the move leaves it; and one in which `local`, `temporal` and `nomad` are each written, keeping a run.
///
/// Expected behavior:
/// - the schema that is not there, the empty one, and the two with no run and no runner, are nobody's for both;
/// - the two that keep a run and name no runner are the local runner's: the local server finds them its own, and the Temporal server another's;
/// - a store that names `local` is the local server's and another's for the Temporal server, one that names `temporal` the reverse, and one that names `nomad` another's for both;
/// - a store that named no runner names none after it is read.
#[test]
fn a_store_names_its_runner_and_one_that_keeps_a_run_and_names_none_is_the_local_runner_s() {
    let nobody = [Ok(None), Ok(None)];
    let local = [Ok(Some(Whose::This)), Ok(Some(Whose::Other))];
    let temporal = [Ok(Some(Whose::Other)), Ok(Some(Whose::This))];
    let neither = [Ok(Some(Whose::Other)), Ok(Some(Whose::Other))];
    let Some(gone) = database("runner_read_gone") else {
        return;
    };
    run(async {
        let pool = Pool::new(&gone).unwrap();
        assert_eq!(read_by_both(&gone, &pool).await, nobody, "empty");
        planted(&gone, &pool, &["DROP SCHEMA #"]).await;
        assert_eq!(read_by_both(&gone, &pool).await, nobody, "not there");
    });
    for (count, kept, word, expected) in [
        (1, None, None, &nobody),
        (1, Some("a"), None, &local),
        (2, None, None, &nobody),
        (2, Some("a"), None, &local),
        (2, Some("a"), Some("local"), &local),
        (2, Some("a"), Some("temporal"), &temporal),
        (2, Some("a"), Some("nomad"), &neither),
    ] {
        let Some(place) = database("runner_read") else {
            return;
        };
        run(async {
            let (pool, tables) = moved(&place, count).await;
            if let Some(run) = kept {
                tables.start(&shop(), &start(run, None)).await.unwrap();
            }
            if let Some(word) = word {
                let written = format!("INSERT INTO @runs_runner VALUES (1, '{word}')");
                planted(&place, &pool, &[&written]).await;
            }

            let read = read_by_both(&place, &pool).await;

            assert_eq!(read, *expected, "{count} {kept:?} {word:?}");
            if count == 2 {
                let held = own(&word.map_or(vec![], |word| vec![word]));
                assert_eq!(words(&place, &pool).await, held);
            }
        });
    }
}

/// What the database meets as a runner is written or read is said as the fault that it is.
///
/// Scenario: in a schema with runs' tables, another tool drops the table of the runner, and a server writes its runner; then, with a table of the runner in its place that holds no word, a server reads it.
///
/// Expected behavior:
/// - the first is a failure with the code of a table that is not there (`42P01`), and the second one with that of a column that is not there (`42703`).
#[test]
fn what_the_database_meets_as_a_runner_is_written_or_read_is_its_fault() {
    let Some(place) = database("runner_fault") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        planted(&place, &pool, &["DROP TABLE @runs_runner"]).await;
        let written = tables.runner_written(ServerRunner::Local).await;
        planted(&place, &pool, &["CREATE TABLE @runs_runner (store bigint)"]).await;
        let [read, _] = read_by_both(&place, &pool).await;

        let codes = [written.map(|_| ()), read.map(|_| ())].map(|met| match met {
            Err(Fault::Failed { sqlstate, said: _ }) => sqlstate,
            other => panic!("{other:?}"),
        });
        assert_eq!(codes, [Some("42P01".to_owned()), Some("42703".to_owned())]);
    });
}

/// A runner whose row was not written, and is not there, is a failure with no code: a server never takes a store in which no runner is written as its own.
///
/// Scenario: in a schema that holds no runner, another tool makes the table of the runner pass over each row that is inserted into it, and a server whose runner is local writes it.
///
/// Expected behavior:
/// - the answer is a failure with no code, which says that the store's runner was taken away as it was written;
/// - the store holds no runner.
#[test]
fn a_runner_that_was_not_written_and_is_not_there_is_a_failure_with_no_code() {
    let Some(place) = database("runner_passed") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        passed_over(&place, &pool, "runs_runner").await;

        let written = tables.runner_written(ServerRunner::Local).await;

        let said = "the store's runner was taken away as it was written".to_owned();
        assert_eq!(
            written,
            Err(Fault::Failed {
                sqlstate: None,
                said
            })
        );
        assert_eq!(words(&place, &pool).await, own(&[]));
    });
}
