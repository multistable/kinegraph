// SPDX-License-Identifier: Apache-2.0
//! How many times a whole run calls its store: a run of each of the runners' suite's cases is driven to its end, and what the wrapper (`kept.rs`) counted of each method is held to one table, [`CALLS`], over SQLite here, with what [`ADDED`] says that the driving adds, and, in `ended/on_postgres.rs`, over a store in Postgres. By the table, the run of each case is read from the store once, by `parts` and by `occurrences`, however many steps it takes.
//!
//! What one call costs is its store's to say: over SQLite it is made in the server's own process, and over Postgres it is one round trip to the database or two, as the head of `kinegraph-runs-postgres` says of each. So a runner that asks its store once more for each job, or reads again what it holds, gives all that the suite asks of it, and is slower where it is deployed over Postgres.

use std::collections::{BTreeMap, BTreeSet};

use kinegraph_runner::{Case, cases};

use super::{Over, held};
use crate::Server;
use crate::driver::go_on;
use crate::plants::Method;

/// The names of the runners' suite's cases, in the suite's order: each has a column of [`CALLS`] and of [`ADDED`].
const CASES: [&str; 5] = [
    "thin_big",
    "thin_small",
    "thin_retried",
    "thin_failed",
    "two_waits",
];

/// How many times each method of the store is called for one run of each of [`CASES`]: each call from the server's start, with the reads that it starts with, until the run has ended and the task is idle, those that the case's one worker causes by its `take`s and its settlements among them. Where a run calls a method another number of times, mend the runner, or change the number and say in the pull request what the call buys.
const CALLS: [(Method, [u32; 5]); 16] = [
    (Method::Named, [0, 0, 0, 0, 0]),
    (Method::Start, [1, 1, 1, 1, 1]),
    (Method::Parts, [1, 1, 1, 1, 1]),
    (Method::Write, [0, 0, 0, 0, 0]),
    (Method::Live, [1, 1, 1, 1, 1]),
    (Method::Occurrences, [1, 1, 1, 1, 1]),
    (Method::Step, [2, 2, 4, 4, 5]),
    (Method::RecordSettled, [1, 0, 3, 3, 0]),
    (Method::RecordFired, [0, 1, 0, 0, 4]),
    (Method::RecordMessage, [0, 0, 0, 0, 0]),
    (Method::Timers, [1, 2, 1, 1, 5]),
    (Method::ReadyAttempts, [1, 1, 5, 5, 2]),
    (Method::Attempt, [1, 0, 3, 3, 0]),
    (Method::HandOut, [1, 0, 3, 3, 0]),
    (Method::Beat, [0, 0, 0, 0, 0]),
    (Method::Limits, [1, 1, 1, 1, 1]),
];

/// How many calls the driving of a case adds to [`CALLS`] over SQLite, though the runner does the same over either store. A store in Postgres makes a call wait, so there the driver looks whether the run has ended once the task is idle ([`Server::record_at_rest`]). Over SQLite it looks at once: where the worker holds no `take` as the run's last occurrence is recorded, the driver finds the run live before the step that ends it, and the worker takes once more, which reads the ready attempts once more. Where a limit of an attempt, at which the task wakes though that attempt has ended, comes before the end of that `take`'s wait, the driver moves the clock there, which reads the limits once more.
const ADDED: [(Method, [u32; 5]); 2] = [
    (Method::ReadyAttempts, [1, 1, 1, 1, 0]),
    (Method::Limits, [0, 0, 1, 1, 0]),
];

/// A run calls each method of its store as many times as the table says, the methods that it never calls among them.
///
/// Scenario: each of the runners' five cases is run on a server of its own, over empty tables: started by starting's `start`, its jobs handed to a worker that waits a minute and settled as the case says, and the clock moved to each instant at which the runner next wakes, until the run has ended; then, once the task is idle, the wrapper's counts are read.
///
/// Expected behavior:
/// - the table's cases are the suite's, in its order;
/// - of each case, each method was called as many times as [`CALLS`] says, with what [`ADDED`] says that the driving adds, and no method that the table does not name was called.
#[test]
fn a_run_calls_its_store_as_many_times_as_the_table_says() {
    calls_as_the_table_says(&Over::Sqlite);
}

/// Holds that a run of each of the runners' suite's cases, on a server of its own whose store `over` gives, calls each method of the store as many times as [`CALLS`] says, with what [`ADDED`] says over SQLite; and names each case and method of which it does not, with how many times it was called and the number that each of the two holds of it.
pub(crate) fn calls_as_the_table_says(over: &Over<'_>) {
    let cases = cases();
    let names: Vec<&str> = cases.iter().map(|case| case.name).collect();
    assert_eq!(names, CASES);
    let mut unlike = Vec::new();
    for (column, case) in cases.iter().enumerate() {
        let counted = counted(over, case);
        let methods: BTreeSet<Method> = (CALLS.iter().map(|(method, _)| *method))
            .chain(counted.keys().copied())
            .collect();
        for method in methods {
            let called = counted.get(&method).copied().unwrap_or_default();
            let says = match stated(over, method, column) {
                Some((calls, added)) if calls + added.unwrap_or_default() == called => continue,
                Some((calls, Some(added))) => format!("says {calls} and ADDED {added}"),
                Some((calls, None)) => format!("says {calls}"),
                None => "does not name it".to_owned(),
            };
            unlike.push(format!(
                "{}, {method:?}: called {called}, where CALLS {says}",
                case.name
            ));
        }
    }
    assert!(unlike.is_empty(), "{}", unlike.join("\n"));
}

/// Returns how many times each method of the store that `over` gives was called for a run of `case`, driven to its end on a server of its own, by the time that the task is idle; a method that was never called is not among them.
fn counted(over: &Over<'_>, case: &Case) -> BTreeMap<Method, u32> {
    let server = Server::over(over.store());
    over.run(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, case).await;
        go_on(&server, &runner, case, &run, &mut Vec::new())
            .await
            .unwrap();
        let _ = runner.idle().await.unwrap();
    });
    held(&server.store.calls).clone()
}

/// Returns the number that [`CALLS`] holds of `method` for the case at `column` of [`CASES`], and, over SQLite, the one that [`ADDED`] holds beside it, where it names the method; none where [`CALLS`] does not name the method.
fn stated(over: &Over<'_>, method: Method, column: usize) -> Option<(u32, Option<u32>)> {
    let of = |rows: &[(Method, [u32; 5])]| {
        (rows.iter())
            .find(|(named, _)| *named == method)
            .map(|(_, calls)| calls[column])
    };
    let added = match over {
        Over::Sqlite => of(&ADDED),
        Over::Postgres(_) => None,
    };
    of(&CALLS).map(|calls| (calls, added))
}
