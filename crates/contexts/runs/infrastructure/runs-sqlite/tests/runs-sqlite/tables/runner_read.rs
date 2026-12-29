// SPDX-License-Identifier: Apache-2.0
//! The store's runner as a server reads it before it opens the store with its settings or moves it: the word written there, the local runner's where none is and the store keeps a run, and nobody's where it names none and keeps none, at any version; the reading writes nothing, and what SQLite meets is the fault that it is.

use std::fs;
use std::path::{Path, PathBuf};

use at_once::at_once;
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::{MAKE_TABLES, Tables, runner_read};
use runs::{ServerRunner, Whose};
use sqlite::{Fault, forward, make};

use crate::files::{MOVES, connection};
use crate::made::{shop, start};
use crate::shared::{PATIENT, folder};

/// Returns whose the store at `path` is as a server of each runner reads it, the local runner first.
fn read_by_both(path: &Path) -> [Result<Option<Whose>, Fault>; 2] {
    ServerRunner::ALL.map(|runner| runner_read(&mut connection(path, PATIENT), runner))
}

/// Returns the path of a database of the test `name`'s own, moved by `moves`, in which each run of `runs` is started in `shop`, and no runner is written.
fn kept(name: &str, moves: &[&str], runs: &[&str]) -> PathBuf {
    let path = folder(name).join("store.db");
    let mut moving = make(&path, PATIENT).unwrap();
    forward(&mut moving, moves).unwrap();
    let tables = Tables::new(moving);
    for run in runs {
        assert!(
            at_once(tables.start(&shop(), &start(run, None)))
                .unwrap()
                .is_ok()
        );
    }
    path
}

/// A store names the runner written in it, ahead of a run that it keeps, and, where none is, it is the local runner's where it keeps a run, at any version, and nobody's where it keeps none; the reading writes no runner.
///
/// Scenario: a server of each runner reads the store's runner of: a database that no move has reached; one that runs' first move alone has reached, without a run and with one; one that both moves have reached, without a run and with one written after the moves, as a build before the second move writes one; and one in which `local`, `temporal` and `nomad` are each written, each keeping a run.
///
/// Expected behavior:
/// - the database that no move reached, and the two with no run and no runner, are nobody's for both;
/// - the two that keep a run and name no runner are the local runner's: the local server finds them its own, and the Temporal server another's;
/// - a store that names `local` is the local server's and another's for the Temporal server, one that names `temporal` the reverse, and one that names `nomad` another's for both, though each keeps a run;
/// - no store that named no runner names one after it is read.
#[test]
fn a_store_names_its_runner_and_one_that_keeps_a_run_and_names_none_is_the_local_runner_s() {
    let unmoved = kept("runner-read-unmoved", &[], &[]);
    let first_empty = kept("runner-read-first-empty", &[MAKE_TABLES], &[]);
    let first_with_a_run = kept("runner-read-first-run", &[MAKE_TABLES], &["a"]);
    let both_empty = kept("runner-read-both-empty", &MOVES, &[]);
    let both_with_a_run = kept("runner-read-both-run", &MOVES, &["a"]);
    let named = ["local", "temporal", "nomad"].map(|word| {
        let path = kept(&format!("runner-read-{word}"), &MOVES, &["a"]);
        connection(&path, PATIENT)
            .execute_batch(&format!(
                "INSERT INTO runs_runner (store, runner) VALUES (1, '{word}')"
            ))
            .unwrap();
        path
    });
    let unnamed = [
        &unmoved,
        &first_empty,
        &first_with_a_run,
        &both_empty,
        &both_with_a_run,
    ];

    let nobody = [&unmoved, &first_empty, &both_empty].map(|path| read_by_both(path));
    let a_run = [&first_with_a_run, &both_with_a_run].map(|path| read_by_both(path));
    let words = named.each_ref().map(|path| read_by_both(path));

    let (this, other) = (Ok(Some(Whose::This)), Ok(Some(Whose::Other)));
    for read in nobody {
        assert_eq!(read, [Ok(None), Ok(None)]);
    }
    assert_eq!(
        a_run,
        [[this.clone(), other.clone()], [this.clone(), other.clone()]]
    );
    assert_eq!(
        words,
        [
            [this.clone(), other.clone()],
            [other.clone(), this],
            [other.clone(), other]
        ]
    );
    for path in &unnamed[3..] {
        let held: Option<String> = connection(path, PATIENT)
            .query_row("SELECT max(runner) FROM runs_runner", [], |row| row.get(0))
            .unwrap();
        assert_eq!(held, None, "{path:?}");
    }
}

/// What SQLite meets as the store's runner is read is said as the fault that it is, as an opening's is: a file that is no database is no database.
///
/// Scenario: a server whose runner is local reads the runner of a file that holds a line of text.
///
/// Expected behavior:
/// - it is no database.
#[test]
fn what_sqlite_meets_as_a_runner_is_read_is_its_fault() {
    let text = folder("runner-read-text").join("store.db");
    fs::write(
        &text,
        "a line of text, and no database at all, long enough to hold a header\n",
    )
    .unwrap();
    let mut reading = sqlite::open_unsettled(&text, PATIENT).unwrap();

    let fault = runner_read(&mut reading, ServerRunner::Local);

    assert_eq!(fault, Err(Fault::NotADatabase));
}
