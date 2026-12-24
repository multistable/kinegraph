// SPDX-License-Identifier: Apache-2.0
//! A read of the local runner's own port answers that what it keeps cannot be read where a row of its tables is not as the adapter writes it: an attempt's or an occurrence's text that is not one as the format writes it, an instant that is not one, or an instant of a timer not written as a statement compares it.

use std::path::Path;

use at_once::at_once;
use graphs::KindAndVersion;
use kept_live_runs::{KeptLiveRuns, NotRead};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::{Instant, MaxJobs, Occurrence};

use crate::files::{connection, database};
use crate::made::shop;
use crate::shared::PATIENT;
use crate::walked::Walk;

/// Returns the instant `seconds` past noon on 24 December 2026.
fn at(seconds: u64) -> Instant {
    let noon: Instant = "2026-12-24T12:00:00Z".parse().unwrap();
    noon.later_by(std::time::Duration::from_secs(seconds))
}

/// Writes `change` to the database at `path` through a connection of its own.
fn changed(path: &Path, change: &str) {
    connection(path, PATIENT).execute_batch(change).unwrap();
}

/// Each read that meets a row not as the adapter writes it answers that it cannot be read.
///
/// Scenario: on a database in a file, a run of the thin workflow, `a`, is started, stepped, its attempt handed out and its settlement recorded; a run of two waits, `b`, is started and stepped. Then, through another connection, `a`'s settlement is written as `[]`, `a`'s attempt's text as `{`, its instant of its hand-out as `noon`, and `b`'s timers' instants as a text of 30 bytes that names no instant; and the adapter is asked `a`'s occurrences, the ready attempts after the attempt's text is written again unreadable with its hand-out undone, `a`'s attempt, and the timers.
///
/// Expected behavior:
/// - each answers that what it keeps cannot be read.
#[test]
fn each_read_that_meets_a_row_not_as_written_is_unreadable() {
    let path = database("unreadable-live");
    let tables = Tables::new(connection(&path, PATIENT));
    let (mut a, start) = Walk::start("thin_big", "a", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &a.step())).unwrap().unwrap();
    at_once(tables.hand_out(&shop(), &a.hand_out(at(0))))
        .unwrap()
        .unwrap();
    let (key, settlement) = (a.attempt().key.clone(), a.settlement("refund"));
    at_once(tables.record_settled(&shop(), &a.run, &key, &settlement, at(1)))
        .unwrap()
        .unwrap();
    a.recorded(Occurrence::AttemptSettled { key, settlement }, at(1));
    let (mut b, start) = Walk::start("two_waits", "b", at(0));
    at_once(tables.start(&shop(), &start)).unwrap().unwrap();
    at_once(tables.step(&shop(), &b.step())).unwrap().unwrap();
    let attempt = a.attempt().clone();
    let kinds = [KindAndVersion::of(&attempt.kind, &attempt.version)];

    changed(&path, "UPDATE runs_occurrences SET occurrence = '[]'");
    let occurrences = at_once(tables.occurrences(&shop(), &a.run)).unwrap();
    changed(
        &path,
        "UPDATE runs_attempts SET attempt = '{', handed_out_at = NULL, ended = 0",
    );
    let ready = at_once(tables.ready_attempts(&shop(), &kinds, at(3600), MaxJobs::MOST)).unwrap();
    changed(&path, "UPDATE runs_attempts SET handed_out_at = 'noon'");
    let kept = at_once(tables.attempt(&shop(), &attempt.key)).unwrap();
    changed(
        &path,
        "UPDATE runs_timers SET at = '2026-13-24T12:00:00.000000000Z'",
    );
    let timers = at_once(tables.timers(at(3600))).unwrap();

    assert_eq!(
        (occurrences.err(), ready.err(), kept.err(), timers.err()),
        (
            Some(NotRead::Unreadable),
            Some(NotRead::Unreadable),
            Some(NotRead::Unreadable),
            Some(NotRead::Unreadable),
        )
    );
}
