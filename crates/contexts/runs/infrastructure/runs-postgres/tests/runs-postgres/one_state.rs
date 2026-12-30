// SPDX-License-Identifier: Apache-2.0
//! A call that reads two of runs' tables reads them as of one state of the rows: a write that another commits between its two statements is in neither.

use std::future::Future;

use kept_runs::KeptRuns;
use kept_starts::{KeptStarts, Written};
use kinegraph_runs_postgres::Tables;
use postgres::Pool;

use crate::made::{as_started, revision, shop, start};
use crate::place::{Place, both, database, run};
use crate::store::{placed, run_of, store};
use crate::waiting::{committed, standing, waited_on};

/// Returns what `asked` answers where another holds `table` whole, in the schema of `place`, until `asked` waits for it, and then commits `writes`.
pub(crate) async fn met<A>(
    place: &Place,
    table: &str,
    writes: &[&str],
    asked: impl Future<Output = A>,
) -> A {
    let apart = Pool::new(place).unwrap();
    let holder = standing(&apart, &[&placed(place, &format!("LOCK TABLE @{table}"))]).await;
    let writes: Vec<String> = writes.iter().map(|text| placed(place, text)).collect();
    let (answer, let_go) = both(
        Box::pin(asked),
        Box::pin(async {
            let holder = waited_on(holder, 1).await;
            committed(
                holder,
                &writes.iter().map(String::as_str).collect::<Vec<_>>(),
            )
            .await
        }),
    )
    .await;
    assert_eq!(let_go, Ok(()));
    answer
}

/// Returns the adapter over the schema of `place`, in which the run `a` was started.
async fn with_a(place: &Place) -> Tables {
    let (_, tables) = store(place).await;
    tables.start(&shop(), &start("a", None)).await.unwrap();
    tables
}

/// A record's number and its parts are read as of one write.
///
/// Scenario: the run `a` is kept; a transaction of another's holds the table of the parts whole; the record of `a` is asked for, and once it waits for the parts, having read the number, the other makes the record's second write, its number and a token, and commits; then the record is asked for again.
///
/// Expected behavior:
/// - the first answer is the record as its start kept it, with no token;
/// - the second is numbered 2 and holds two parts.
#[test]
fn a_record_is_read_as_of_one_write() {
    let Some(place) = database("one_record") else {
        return;
    };
    run(async {
        let tables = with_a(&place).await;
        let (space, a) = (shop(), run_of("a"));
        let writes = [
            "UPDATE @runs_records SET number = 2",
            "INSERT INTO @runs_parts VALUES ('shop', 'a', 'tokens', 't', '0', 2, '{}')",
        ];

        let read = met(
            &place,
            "runs_parts",
            &writes,
            tables.parts(&space, &a, None),
        )
        .await;
        let again = tables.parts(&space, &a, None).await.unwrap().unwrap();

        assert_eq!(read, Ok(Some(as_started())));
        assert_eq!((again.number.get(), again.parts.len()), (2, 2));
    });
}

/// What a start was kept with is read as of one state, before the run's end or after it.
///
/// Scenario: the run `a` is kept; a transaction of another's holds the table of the starts whole; what the start of `a` was kept with is asked for, and once it waits for the `started`, having read that the run has not ended, the other ends the run, its mark and its `started`, and commits; then it is asked for again.
///
/// Expected behavior:
/// - the first answer is what the start was kept with;
/// - the second is none.
#[test]
fn a_start_is_read_back_as_of_before_the_run_s_end_or_after_it() {
    let Some(place) = database("one_start") else {
        return;
    };
    run(async {
        let tables = with_a(&place).await;
        let (space, a) = (shop(), run_of("a"));
        let writes = [
            "UPDATE @runs_records SET ended = true",
            "DELETE FROM @runs_started",
        ];

        let read = met(&place, "runs_started", &writes, tables.written(&space, &a)).await;
        let again = tables.written(&space, &a).await;

        let kept = start("a", None);
        assert_eq!(
            read,
            Ok(Some(Written {
                started: kept.started,
                at: kept.at,
                revision: revision(),
            }))
        );
        assert_eq!(again, Ok(None));
    });
}
