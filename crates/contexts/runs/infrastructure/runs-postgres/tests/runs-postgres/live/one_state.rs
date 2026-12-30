// SPDX-License-Identifier: Apache-2.0
//! Each read of the port that asks two things or more reads them as of one state of the rows: the end of every run, which another commits while the read waits for the last table that it asks, is in none of what it gives.

use std::num::NonZeroU64;

use kept_live_runs::{KeptLiveRuns, Limit, Limits, Occurrences, ReadyAttempts, Timers};
use kept_runs::KeptRuns;
use runs::MaxJobs;

use super::kept;
use crate::made::shop;
use crate::one_state::met;
use crate::place::{database, run};
use crate::store::store;
use crate::walked::{Walking, at, begin, kit};

/// What another writes in the tables of live runs, and in that of the records, as it ends every run.
const ENDED: [&str; 5] = [
    "UPDATE @runs_records SET ended = true",
    "DELETE FROM @runs_occurrences",
    "DELETE FROM @runs_progress",
    "DELETE FROM @runs_timers",
    "UPDATE @runs_attempts SET attempt = NULL",
];

/// The live runs are read with how far each came as of one state.
///
/// Scenario: in a schema as `kept` leaves it, a transaction of another's holds the table of the progress whole; the live runs are asked for, and once the read waits for it, having read which runs are live, the other ends every run and commits; then they are asked for again.
///
/// Expected behavior:
/// - the first answer is the five runs as they were, of which `d` took none and each other one;
/// - the second is none.
#[test]
fn the_live_runs_are_read_as_of_one_state() {
    let Some(place) = database("one_live") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        kept(&tables, &kit()).await;

        let during = met(&place, "runs_progress", &ENDED, tables.live()).await;

        let taken: Vec<_> = (during.unwrap().into_iter())
            .map(|live| (live.run.0, live.taken.map(NonZeroU64::get)))
            .collect();
        let of = |run: &str, taken| (run.to_owned(), taken);
        assert_eq!(
            taken,
            [
                of("a", Some(1)),
                of("b", Some(1)),
                of("c", Some(1)),
                of("d", None),
                of("e", Some(1))
            ]
        );
        assert_eq!(tables.live().await, Ok(vec![]));
    });
}

/// A run's occurrences are read with the number of the last taken as of one state.
///
/// Scenario: as for the live runs, but `a`'s occurrences are asked for, which the read has read as it waits for the progress.
///
/// Expected behavior:
/// - the first answer is the run's two occurrences, of which it took one;
/// - the second is none.
#[test]
fn a_run_s_occurrences_are_read_as_of_one_state() {
    let Some(place) = database("one_occurrences") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, asks) = (shop(), kept(&tables, &kit()).await);
        let read = || tables.occurrences(&space, &asks.a);

        let during = met(&place, "runs_progress", &ENDED, read()).await.unwrap();

        assert_eq!(
            (during.recorded.len(), during.taken.map(NonZeroU64::get)),
            (2, Some(1))
        );
        assert_eq!(read().await, Ok(Occurrences::default()));
    });
}

/// The timers that came are read with the next instant as of one state.
///
/// Scenario: as for the live runs, but the timers that came by forty-five seconds past noon are asked for, and the other holds the table of the timers.
///
/// Expected behavior:
/// - the first answer is the timers as they were: `a`'s, `b`'s first and `c`'s, each thirty seconds past noon, and the instant of `b`'s second, sixty past it;
/// - the second is none, and no next.
#[test]
fn the_timers_are_read_as_of_one_state() {
    let Some(place) = database("one_timers") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        kept(&tables, &kit()).await;
        let read = || tables.timers(at(45));

        let during = met(&place, "runs_timers", &ENDED, read()).await.unwrap();

        let came: Vec<_> = (during.came.iter())
            .map(|timer| (timer.run.0.as_str(), timer.at))
            .collect();
        assert_eq!(
            (came, during.next),
            (
                vec![("a", at(30)), ("b", at(30)), ("c", at(30))],
                Some(at(60))
            )
        );
        assert_eq!(read().await, Ok(Timers::default()));
    });
}

/// The ready attempts are read with the next ready instant as of one state.
///
/// Scenario: as for the live runs, but a run `y` of the thin workflow, started a hundred seconds past noon, is stepped too, which opens an attempt ready then; the attempts ready at noon are asked for, and the other holds the table of the attempts.
///
/// Expected behavior:
/// - the first answer is the attempts as they were: `a`'s at `again` and `c`'s at `refund`, and the instant at which `y`'s is ready;
/// - the second is none, and no next.
#[test]
fn the_ready_attempts_are_read_as_of_one_state() {
    let Some(place) = database("one_ready") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let (space, kit) = (shop(), kit());
        let asks = kept(&tables, &kit).await;
        let (mut y, start) = begin(&kit.thin, "y", at(100));
        tables.start(&space, &start).await.unwrap();
        tables.step(&space, &y.step()).await.unwrap();
        let read = || tables.ready_attempts(&space, &asks.kinds, at(0), MaxJobs::MOST, &[]);

        let during = met(&place, "runs_attempts", &ENDED, read()).await.unwrap();

        let ready: Vec<_> = (during.attempts.iter())
            .map(|ready| (ready.run.0.as_str(), ready.attempt.node.0.as_str()))
            .collect();
        assert_eq!(
            (ready, during.next),
            (vec![("a", "again"), ("c", "refund")], Some(at(100)))
        );
        assert_eq!(read().await, Ok(ReadyAttempts::default()));
    });
}

/// The limits that came are read with the next as of one state.
///
/// Scenario: as for the live runs, but the limits that came by a hundred seconds past noon are asked for, and the other holds the table of the attempts.
///
/// Expected behavior:
/// - the first answer is the limits as they were: `c`'s attempt at `refund`, which has waited its sixty seconds, and its attempt at `again`, lost ninety seconds past noon, and the instant at which `a`'s at `again` has waited its three hundred;
/// - the second is none, and no next.
#[test]
fn the_limits_are_read_as_of_one_state() {
    let Some(place) = database("one_limits") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        kept(&tables, &kit()).await;
        let read = || tables.limits(at(100));

        let during = met(&place, "runs_attempts", &ENDED, read()).await.unwrap();

        let passed: Vec<_> = (during.passed.iter())
            .map(|limit| (limit.run.0.as_str(), limit.first.limit, limit.first.at))
            .collect();
        assert_eq!(
            (passed, during.next),
            (
                vec![("c", Limit::Wait, at(60)), ("c", Limit::Lost, at(90))],
                Some(at(300))
            )
        );
        assert_eq!(read().await, Ok(Limits::default()));
    });
}
