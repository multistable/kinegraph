// SPDX-License-Identifier: Apache-2.0
//! Each read of the local runner's own port of more than one statement, made while steps are made through another connection, reads the store as it was before the steps or as it is after them, never some of each: a run's occurrences, the live runs, the timers that came and the ready attempts.

use std::fmt::Debug;
use std::fs;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use at_once::at_once;
use graphs::KindAndVersion;
use kept_live_runs::{KeptLiveRuns, Occurrences, ReadyAttempts, StepWrite, Timers};
use kept_runs::KeptRuns;
use kinegraph_runs_sqlite::Tables;
use runs::{MaxJobs, RunId};

use crate::files::{at, connection, database};
use crate::made::shop;
use crate::racing::inside;
use crate::shared::{PATIENT, folder};
use crate::walked::{Walking, begin, kit, settled};

/// A database in which four runs wait for a step each, with those steps: what the reads are read over.
struct Before {
    /// The database, which every connection to it has let go of, so that a copy of its file is the whole of it.
    path: PathBuf,
    /// The steps, in their order: the one that ends `e`, and the first of `w`, `x` and `y`.
    steps: Arc<Vec<StepWrite>>,
    /// The run `e`, which the first of the steps ends.
    ended: RunId,
    /// The kind of the thin workflow's attempts.
    kinds: [KindAndVersion; 1],
}

/// Returns the database that the read of the test `name` is read over, in a folder of its own: `e`, a run of the thin workflow walked to its attempt handed out and its settlement recorded; `w`, a run of two waits, started; `x` and `y`, runs of the thin workflow started at the day's noon and a hundred seconds after it; with the step that takes `e`'s settlement and ends it, and the first step of each of the others, which sets `w`'s two timers, at thirty and sixty seconds, and opens an attempt of `x` and of `y`, each ready from its start.
fn before(name: &str) -> Before {
    let path = database(&format!("{name}-kept"));
    let tables = Tables::new(connection(&path, PATIENT));
    let kit = kit();
    let mut e = settled(&tables, &kit, "e");
    let [mut w, mut x, mut y] = [
        (&kit.two_waits, "w", 0),
        (&kit.thin, "x", 0),
        (&kit.thin, "y", 100),
    ]
    .map(|(walked, run, seconds)| {
        let (walk, start) = begin(walked, run, at(seconds));
        at_once(tables.start(&shop(), &start)).unwrap().unwrap();
        walk
    });
    let steps = vec![e.step(), w.step(), x.step(), y.step()];
    let attempt = x.attempt("refund").unwrap();
    let kinds = [KindAndVersion::of(&attempt.kind, &attempt.version)];
    drop(tables);
    Before {
        path,
        steps: Arc::new(steps),
        ended: e.run.clone(),
        kinds,
    }
}

/// Returns a copy of `before`'s database, in a folder of `name`'s own.
fn copied(before: &Before, name: &str) -> PathBuf {
    let path = folder(name).join("store.db");
    fs::copy(&before.path, &path).unwrap();
    path
}

/// Holds `read` to one state: for each count of the instructions that SQLite runs for it, from 1, over a copy of `before`'s database, it is read through an adapter whose connection, once it has run that count, has another adapter make `before`'s steps; the counts end at the first at which the read is done before the steps are made. Returns what it reads before the steps, what it reads after them, and at how many counts the steps were made during it.
fn held<T: PartialEq + Debug>(
    before: &Before,
    name: &str,
    read: impl Fn(&Tables) -> T,
) -> (T, T, usize) {
    let path = copied(before, &format!("{name}-before"));
    let unstepped = read(&Tables::new(connection(&path, PATIENT)));
    let stepped = {
        let tables = Tables::new(connection(&path, PATIENT));
        for step in before.steps.iter() {
            at_once(tables.step(&shop(), step)).unwrap().unwrap();
        }
        read(&tables)
    };
    let mut made_inside = 0;
    for count in 1.. {
        let path = copied(before, &format!("{name}-{count}"));
        let read_during = during(&path, count, &before.steps, &read);
        let Some(read) = read_during else {
            break;
        };
        made_inside += 1;
        assert!(
            read == unstepped || read == stepped,
            "{name} at {count}: {read:?}"
        );
    }
    (unstepped, stepped, made_inside)
}

/// Returns what `read` reads over the database at `path` through an adapter whose connection, once it has run `count` of SQLite's instructions, has another adapter make `steps`, each kept; none where the read was done before the steps were made.
fn during<T>(
    path: &Path,
    count: usize,
    steps: &Arc<Vec<StepWrite>>,
    read: impl Fn(&Tables) -> T,
) -> Option<T> {
    let mut own = connection(path, PATIENT);
    let other = Tables::new(connection(path, PATIENT));
    let steps = Arc::clone(steps);
    let made = inside(&mut own, count, move || {
        (steps.iter())
            .map(|step| at_once(other.step(&shop(), step)))
            .collect::<Option<Vec<_>>>()
    });
    let read = read(&Tables::new(own));
    let kept = made.answered()?;
    assert!(kept.iter().all(Result::is_ok), "at {count}: {kept:?}");
    Some(read)
}

/// A read of a run's occurrences during the step that ends it reads them as they were before it, or as they are after it.
///
/// Scenario: over the database of `before`, `e`'s occurrences are read during the steps, at each count of the instructions that SQLite runs for the read, as `held` says.
///
/// Expected behavior:
/// - each read during the steps gives the occurrences as they were before them, two with one taken, or as they are after them, none;
/// - the steps are made during the read at more than one count.
#[test]
fn a_run_s_occurrences_read_during_a_step_are_read_before_it_or_after_it() {
    let before = before("occurrences");
    let run = before.ended.clone();
    let (unstepped, stepped, made_inside) = held(&before, "occurrences", |tables| {
        at_once(tables.occurrences(&shop(), &run)).unwrap().unwrap()
    });
    assert_eq!(
        (
            unstepped.recorded.len(),
            unstepped.taken.map(NonZeroU64::get)
        ),
        (2, Some(1))
    );
    assert_eq!((stepped, made_inside > 1), (Occurrences::default(), true));
}

/// A read of the live runs during steps reads them as they were before the steps, or as they are after them.
///
/// Scenario: over the database of `before`, the live runs are read during the steps, at each count of the instructions that SQLite runs for the read, as `held` says.
///
/// Expected behavior:
/// - each read during the steps gives the live runs as they were before them, `e` among them having taken one occurrence and the others none, or as they are after them, `w`, `x` and `y` each having taken one;
/// - the steps are made during the read at more than one count.
#[test]
fn the_live_runs_read_during_steps_are_read_before_them_or_after_them() {
    let before = before("live");
    let (unstepped, stepped, made_inside) = held(&before, "live", |tables| {
        at_once(tables.live()).unwrap().unwrap()
    });
    let taken = |runs: &[kept_live_runs::LiveRun]| {
        (runs.iter())
            .map(|run| (run.run.0.clone(), run.taken.map(NonZeroU64::get)))
            .collect::<Vec<_>>()
    };
    let named = |run: &str, taken: Option<u64>| (run.to_owned(), taken);
    assert_eq!(
        (taken(&unstepped), taken(&stepped), made_inside > 1),
        (
            vec![
                named("e", Some(1)),
                named("w", None),
                named("x", None),
                named("y", None)
            ],
            vec![
                named("w", Some(1)),
                named("x", Some(1)),
                named("y", Some(1))
            ],
            true
        )
    );
}

/// A read of the timers during steps reads those that came, and the next, as they were before the steps, or as they are after them.
///
/// Scenario: over the database of `before`, the timers that came by forty-five seconds past noon are read during the steps, at each count of the instructions that SQLite runs for the read, as `held` says.
///
/// Expected behavior:
/// - each read during the steps gives the timers as they were before them, none and no next, or as they are after them, `w`'s first, with its second next;
/// - the steps are made during the read at more than one count.
#[test]
fn the_timers_read_during_steps_are_read_before_them_or_after_them() {
    let before = before("timers");
    let (unstepped, stepped, made_inside) = held(&before, "timers", |tables| {
        at_once(tables.timers(at(45))).unwrap().unwrap()
    });
    assert_eq!(
        (unstepped, stepped.came.len(), stepped.next, made_inside > 1),
        (Timers::default(), 1, Some(at(60)), true)
    );
}

/// A read of the ready attempts during steps reads those that are ready, and the next ready instant, as they were before the steps, or as they are after them.
///
/// Scenario: over the database of `before`, the attempts of the thin workflow's kind ready by fifty seconds past noon are read during the steps, at each count of the instructions that SQLite runs for the read, as `held` says.
///
/// Expected behavior:
/// - each read during the steps gives the ready attempts as they were before them, none and no next, or as they are after them, `x`'s, with `y`'s ready instant next;
/// - the steps are made during the read at more than one count.
#[test]
fn the_ready_attempts_read_during_steps_are_read_before_them_or_after_them() {
    let before = before("ready");
    let kinds = before.kinds.clone();
    let (unstepped, stepped, made_inside) = held(&before, "ready", |tables| {
        at_once(tables.ready_attempts(&shop(), &kinds, at(50), MaxJobs::MOST))
            .unwrap()
            .unwrap()
    });
    let runs = (stepped.attempts.iter())
        .map(|ready| ready.run.0.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        (unstepped, runs, stepped.next, made_inside > 1),
        (
            ReadyAttempts::default(),
            vec!["x".to_owned()],
            Some(at(100)),
            true
        )
    );
}
