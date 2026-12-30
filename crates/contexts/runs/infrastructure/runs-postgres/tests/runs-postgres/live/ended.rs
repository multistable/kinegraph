// SPDX-License-Identifier: Apache-2.0
//! A step that ends its run leaves in the tables what a write of the port that keeps the runs leaves as it ends one.

use kept_live_runs::KeptLiveRuns;
use kept_runs::KeptRuns;

use super::kept;
use crate::ended::rows_of;
use crate::made::shop;
use crate::place::{database, run};
use crate::store::store;
use crate::walked::{Walking, kit, settled};

/// A run that a step ends, and one that a write ends at the same point, leave the same rows, and every other run keeps its own.
///
/// Scenario: in a schema as `kept` leaves it, `e`, a run of the thin workflow whose attempt was handed out and settled, is ended by the step that takes the settlement; and `f`, a run of the same workflow walked to the same point, is ended by a write of the port that keeps the runs, past its record. The rows of both are read, and those of `a` before the two and after them.
///
/// Expected behavior:
/// - each holds its record, ended, and its attempt's key and marks, with no text, and nothing else;
/// - `a` holds every row that it held.
#[test]
fn a_run_that_a_step_ends_and_one_that_a_write_ends_leave_the_same_rows() {
    let Some(place) = database("live_ended") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let (space, kit) = (shop(), kit());
        let asks = kept(&tables, &kit).await;
        let f = settled(&tables, &kit, "f").await;
        let a = rows_of(&place, &pool, "a").await;

        tables.step(&space, &asks.ending).await.unwrap();
        tables.write(&space, &f.run, &f.ending()).await.unwrap();

        for (run, number) in [("e", 4), ("f", f.record.number.get() + 1)] {
            let rows = rows_of(&place, &pool, run).await;
            let key = f
                .attempt("refund")
                .unwrap()
                .key
                .0
                .replace("\"f\"", &format!("\"{run}\""));
            assert_eq!(
                rows,
                [
                    format!("record {number} true"),
                    format!("attempt {key} true true none")
                ]
            );
        }
        assert_eq!((a.len(), rows_of(&place, &pool, "a").await), (7, a));
    });
}
