// SPDX-License-Identifier: Apache-2.0
//! The store's runner: the move that makes its table writes `local` into a store that keeps a run and nothing into one that keeps none, and a server's runner is written where none is and read back in one transaction, so that the first written is the store's, and every other runner, and every word that the build does not know, is another's; of two written at once, one is written and both agree. What SQLite meets is said as the fault that it is.

use std::num::NonZeroU64;
use std::path::{Path, PathBuf};

use at_once::at_once;
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::{MAKE_TABLES, Tables, Whose};
use runs::record::RecordWrite;
use runs::{RunId, ServerRunner};
use sqlite::{Fault, OptionalExtension, forward, make};

use crate::damaging::damaged_past_its_schema;
use crate::files::{MOVES, connection, database};
use crate::made::{shop, start};
use crate::racing::raced;
use crate::shared::{HASTY, PATIENT, folder};

/// Returns the word of the store's runner that the database at `path` holds, as its bytes, or none where it holds no row.
fn runner(path: &Path) -> Option<Vec<u8>> {
    connection(path, PATIENT)
        .query_row("SELECT CAST(runner AS BLOB) FROM runs_runner", [], |row| {
            row.get(0)
        })
        .optional()
        .unwrap()
}

/// Returns the path of a database of the test `name`'s own in which runs' first move alone was made, and `runs` were each started in `shop` with no key, those of `ended` ended then by a write numbered 2.
fn before_the_runner(name: &str, runs: &[&str], ended: &[&str]) -> PathBuf {
    let path = folder(name).join("store.db");
    let mut moved = make(&path, PATIENT).unwrap();
    forward(&mut moved, &[MAKE_TABLES]).unwrap();
    let tables = Tables::new(moved);
    for run in runs {
        let kept = at_once(tables.start(&shop(), &start(run, None))).unwrap();
        assert!(kept.is_ok(), "{run}");
    }
    for run in ended {
        let ending = RecordWrite {
            number: NonZeroU64::MIN.saturating_add(1),
            parts: Vec::new(),
            ends: true,
        };
        let written = at_once(tables.write(&shop(), &RunId((*run).to_owned()), &ending));
        assert!(written.is_some_and(|written| written.is_ok()), "{run}");
    }
    path
}

/// Moves the database at `path` by runs' two moves, and returns the adapter over it.
fn moved(path: &Path) -> Tables {
    let mut moving = connection(path, PATIENT);
    forward(&mut moving, &MOVES).unwrap();
    Tables::new(moving)
}

/// A store that keeps a run as the runner's table is made, ended or not, is the local runner's: until that move, only the local runner served a store.
///
/// Scenario: in two databases, runs' first move alone is made; one keeps the live run `a`, the other the run `a`, ended by a write; each is moved by runs' two moves, and a server whose runner is Temporal writes its runner into each.
///
/// Expected behavior:
/// - each holds `local` once it is moved;
/// - the server whose runner is Temporal finds each the other runner's, and each still holds `local`.
#[test]
fn a_store_moved_with_a_run_in_it_is_the_local_runner_s() {
    let live = before_the_runner("runner-moved-live", &["a"], &[]);
    let ended = before_the_runner("runner-moved-ended", &["a"], &["a"]);

    let tables = [moved(&live), moved(&ended)];
    let held = [runner(&live), runner(&ended)];
    let whose = tables.map(|tables| tables.runner_written(ServerRunner::Temporal));

    let local = Some(b"local".to_vec());
    assert_eq!(held, [local.clone(), local.clone()]);
    assert_eq!(whose, [Ok(Whose::Other), Ok(Whose::Other)]);
    assert_eq!([runner(&live), runner(&ended)], [local.clone(), local]);
}

/// A store that keeps no run as the runner's table is made holds no runner, and the first server that writes its runner into it makes it its runner's.
///
/// Scenario: in a database, runs' first move alone is made and nothing is kept; it is moved by runs' two moves, and a server whose runner is Temporal writes its runner into it.
///
/// Expected behavior:
/// - it holds no runner once it is moved;
/// - the server finds it its own runner's, and it holds `temporal`.
#[test]
fn a_store_moved_with_no_run_in_it_holds_no_runner() {
    let path = before_the_runner("runner-moved-empty", &[], &[]);

    let tables = moved(&path);
    let held = runner(&path);
    let whose = tables.runner_written(ServerRunner::Temporal);

    assert_eq!(held, None);
    assert_eq!(whose, Ok(Whose::This));
    assert_eq!(runner(&path), Some(b"temporal".to_vec()));
}

/// The first runner written is the store's, and stays so: the same runner written again finds it its own, and another finds it another's and does not change it.
///
/// Scenario: on a database that holds no runner, a server whose runner is local writes it, then another such server, then a server whose runner is Temporal.
///
/// Expected behavior:
/// - the two whose runner is local find the store their own runner's, and the one whose runner is Temporal finds it another's;
/// - the store holds `local`.
#[test]
fn the_first_runner_written_is_the_store_s_and_a_second_is_the_other() {
    let path = database("runner-first");
    let tables = Tables::new(connection(&path, PATIENT));

    let whose = [
        tables.runner_written(ServerRunner::Local),
        tables.runner_written(ServerRunner::Local),
        tables.runner_written(ServerRunner::Temporal),
    ];

    assert_eq!(whose, [Ok(Whose::This), Ok(Whose::This), Ok(Whose::Other)]);
    assert_eq!(runner(&path), Some(b"local".to_vec()));
}

/// Of two servers of two runners that write their runners into one store at once, one is written, and both agree on whose the store is.
///
/// Scenario: on a database in a file that holds no runner, two connections of their own, while a third holds the write lock, write the local runner and the Temporal runner at once.
///
/// Expected behavior:
/// - one finds the store its own runner's and the other finds it another's;
/// - the store holds the runner of the one that found it its own.
#[test]
fn of_two_runners_written_at_once_one_is_written_and_both_agree() {
    let path = database("runner-at-once");

    let (local, temporal) = raced(
        &path,
        Tables::new,
        |tables| tables.runner_written(ServerRunner::Local),
        |tables| tables.runner_written(ServerRunner::Temporal),
    );

    let written = match (local, temporal) {
        (Ok(Whose::This), Ok(Whose::Other)) => b"local".to_vec(),
        (Ok(Whose::Other), Ok(Whose::This)) => b"temporal".to_vec(),
        both => panic!("{both:?}"),
    };
    assert_eq!(runner(&path), Some(written));
}

/// A word that this build does not know is another runner's, as one that a later build serves, and it is not changed: a word of no runner, the empty word, and a word that is not UTF-8.
///
/// Scenario: on three databases, another tool writes the store's runner as `nomad`, as the empty word, and as the bytes `0xff 0xfe`; a server whose runner is local writes its runner into each.
///
/// Expected behavior:
/// - it finds each store another runner's;
/// - each still holds the word that was written.
#[test]
fn a_word_that_the_build_does_not_know_is_another_runner_s() {
    let words: [(&str, &[u8]); 3] = [
        ("'nomad'", b"nomad"),
        ("''", b""),
        ("CAST(x'fffe' AS TEXT)", b"\xff\xfe"),
    ];
    for (number, (written, word)) in words.into_iter().enumerate() {
        let path = database(&format!("runner-unknown-{number}"));
        connection(&path, PATIENT)
            .execute_batch(&format!(
                "INSERT INTO runs_runner (store, runner) VALUES (1, {written})"
            ))
            .unwrap();
        let tables = Tables::new(connection(&path, PATIENT));

        let whose = tables.runner_written(ServerRunner::Local);

        assert_eq!(whose, Ok(Whose::Other), "{written}");
        assert_eq!(runner(&path), Some(word.to_vec()), "{written}");
    }
}

/// What SQLite meets as a runner is written is said as the fault that it is, as an opening's is: a table that another tool dropped, and an interrupted statement, are a failure in SQLite's words; a damaged page is no database; another's write lock held past the busy time is busy.
///
/// Scenario: on four databases that hold no runner, a server whose runner is local writes its runner: once another tool has dropped `runs_runner`; once every page but those of the schema is overwritten with `0xff`; through a connection whose progress handler asks SQLite to interrupt each statement; and through one that waits 50 ms while another connection holds the write lock.
///
/// Expected behavior:
/// - the first is a failure in which SQLite says that there is no such table, the second is no database, the third a failure in which SQLite says that it was interrupted, and the fourth busy.
#[test]
fn what_sqlite_meets_as_a_runner_is_written_is_its_fault() {
    let dropped = database("runner-dropped");
    connection(&dropped, PATIENT)
        .execute_batch("DROP TABLE runs_runner")
        .unwrap();
    let damaged = database("runner-damaged");
    damaged_past_its_schema(&damaged);
    let interrupted = database("runner-interrupted");
    let mut stopped = connection(&interrupted, PATIENT);
    stopped.progress_handler(1, Some(|| true)).unwrap();
    let locked = database("runner-locked");
    let holder = connection(&locked, PATIENT);
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();

    let faults = [
        Tables::new(connection(&dropped, PATIENT)).runner_written(ServerRunner::Local),
        Tables::new(connection(&damaged, PATIENT)).runner_written(ServerRunner::Local),
        Tables::new(stopped).runner_written(ServerRunner::Local),
        Tables::new(connection(&locked, HASTY)).runner_written(ServerRunner::Local),
    ];

    holder.execute_batch("ROLLBACK").unwrap();
    let said = |fault: &Result<Whose, Fault>| match fault {
        Err(Fault::Failed { said }) => said.clone(),
        other => format!("{other:?}"),
    };
    assert!(said(&faults[0]).contains("no such table"), "{faults:?}");
    assert_eq!(faults[1], Err(Fault::NotADatabase));
    assert_eq!(said(&faults[2]), "interrupted", "{faults:?}");
    assert_eq!(faults[3], Err(Fault::Busy));
}
