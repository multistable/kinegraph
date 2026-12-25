// SPDX-License-Identifier: Apache-2.0
//! A run that is set aside (local §7), as its step cannot be made or the store cannot read back what it holds of it: it is not stepped and none of its attempts is handed out, nor do they take the place of another run's in a `take`; what is recorded for it stays, the server says so once at `error`, and a server that starts again goes on with it.

use std::sync::Arc;
use std::time::Duration;

use kept_live_runs::{NotFired, NotHandedOut, NotSettled, NotStepped};
use kinegraph_deployments::Kept;
use kinegraph_runner_local::NotAnswered;
use log::Level;
use runs::{BeatVerdict, Job, RunId};
use starting::{CheckedGraphs, Waiters};

use crate::driver::{handed, settle_each, settled, take_of};
use crate::keeping_deployments::Keeping;
use crate::limits::beat;
use crate::moved::MovedClock;
use crate::plants::{Method, Plant};
use crate::said::{listen, said_with};
use crate::{Server, case, on_one_thread, revision, shop, workflow_of};

/// What makes a step of the run unmade on the second server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// The store cannot read back the run's record.
    Unreadable,
    /// The run's record holds a part that this build cannot read.
    NotARecord,
    /// The run's record is read with no part of a firing, so that it does not hold, as waiting to be handed out, the attempt that the store keeps as ready.
    NotItsAttempts,
    /// No revision is kept under the run's revision's digest.
    Unkept,
    /// The texts kept under the run's revision's digest are another workflow's.
    NotItsRevision,
    /// The run's record names a revision that this build's check refuses, as one that an earlier build kept: its document with no manifest.
    Refused,
    /// The run's occurrences are read without its `started`, so that the machine is handed its second occurrence first.
    Unapplied,
    /// The store cannot read back what it holds of the run as it reads its occurrences.
    OccurrencesUnreadable,
    /// The store cannot read back what it holds of the run as it keeps the step that takes its first attempt's settlement, which the first server did not keep.
    StepUnreadable,
    /// The store cannot read back what it holds of the run as it hands out its second attempt.
    HandOutUnreadable,
    /// The store cannot read back what it holds of the run as it records its first attempt's settlement, which the worker gives twice.
    SettleUnreadable,
    /// The store cannot read back what it holds of a run of the two waits as it records its first timer's firing.
    FireUnreadable,
}

impl Fault {
    /// Returns the words that end the server's line of the case; of a refused revision, whose digest is `digest`, those before the rules' names.
    fn said(self, digest: &str) -> String {
        let said = match self {
            Self::Unreadable
            | Self::OccurrencesUnreadable
            | Self::StepUnreadable
            | Self::HandOutUnreadable
            | Self::SettleUnreadable
            | Self::FireUnreadable => "the store cannot read back what it holds of the run",
            Self::NotARecord => "its record holds a part that this build cannot read",
            Self::NotItsAttempts => {
                "its record does not agree with the attempts that the store keeps of it"
            }
            Self::Unkept => "no revision is kept under its revision's digest",
            Self::NotItsRevision => {
                "its revision cannot be read back, or its texts are not the revision that they were kept as"
            }
            Self::Refused => {
                return format!("this build's check refuses its revision {digest}, by the rules ");
            }
            Self::Unapplied => "the machine refuses its occurrence",
        };
        said.to_owned()
    }
}

/// Returns the revision of the thin workflow whose refund fails twice as an earlier build may have kept it, which this build's check refuses: its document with no manifest.
fn refused() -> Kept {
    let thin = case("thin_retried");
    crate::kept_texts::kept(&workflow_of(&thin), thin.document, &[])
}

/// Returns the server that starts over `before`'s store with `fault`, its clock where `before`'s stands.
fn with(before: &Server, fault: Fault) -> Server {
    let deployments = Arc::new(Keeping::default());
    let thin = revision(&case("thin_retried"));
    let was = thin.digest.clone();
    match fault {
        Fault::Unkept => {}
        Fault::NotItsRevision => {
            let other = revision(&case("two_waits"));
            let astray = Kept {
                document: other.document,
                ..thin
            };
            deployments.deploy(&shop(), &[astray]);
        }
        Fault::Refused => deployments.deploy(&shop(), &[refused()]),
        Fault::FireUnreadable => deployments.deploy(&shop(), &[revision(&case("two_waits"))]),
        Fault::Unreadable
        | Fault::NotARecord
        | Fault::NotItsAttempts
        | Fault::Unapplied
        | Fault::OccurrencesUnreadable
        | Fault::StepUnreadable
        | Fault::HandOutUnreadable
        | Fault::SettleUnreadable => {
            deployments.deploy(&shop(), &[thin]);
        }
    }
    let server = Server {
        store: Arc::new(before.store.again()),
        deployments,
        graphs: Arc::new(CheckedGraphs::default()),
        waiters: Arc::new(Waiters::default()),
        clock: Arc::new(MovedClock::new(before.now())),
    };
    let unreadable = kept_live_runs::NotRead::Unreadable;
    match fault {
        Fault::Unreadable => server.store.plant(
            Method::Parts,
            1,
            Plant::PartsUnread(kept_runs::NotRead::Unreadable),
        ),
        Fault::NotARecord => server.store.plant(Method::Parts, 1, Plant::PartsDamaged),
        Fault::NotItsAttempts => server.store.plant(Method::Parts, 1, Plant::FiringsLeftOut),
        Fault::Unapplied => server
            .store
            .plant(Method::Occurrences, 1, Plant::StartedDropped),
        Fault::Refused => {
            let named = refused().digest;
            server
                .store
                .plant(Method::Parts, 1, Plant::RevisionNamed { was, named });
        }
        Fault::OccurrencesUnreadable => {
            server
                .store
                .plant(Method::Occurrences, 1, Plant::Unread(unreadable));
        }
        Fault::StepUnreadable => {
            let plant = Plant::Stepped(NotStepped::Unreadable);
            server.store.plant(Method::Step, 1, plant);
        }
        Fault::HandOutUnreadable => {
            let plant = Plant::HandedOut(NotHandedOut::Unreadable);
            server.store.plant(Method::HandOut, 1, plant);
        }
        Fault::SettleUnreadable => {
            for number in [1, 2] {
                let plant = Plant::Settled(NotSettled::Unreadable);
                server.store.plant(Method::RecordSettled, number, plant);
            }
        }
        Fault::FireUnreadable => {
            server
                .store
                .plant(Method::RecordFired, 1, Plant::Fired(NotFired::Unreadable));
        }
        Fault::Unkept | Fault::NotItsRevision => {}
    }
    server
}

/// Returns the run that `first` carries out before a server starts with `fault`, and the jobs that its worker holds unsettled: of the two waits, a run started and the clock moved to its first timer; where the store cannot read the settlement back, a run of the thin workflow whose refund fails twice, its first attempt handed out; else such a run whose first attempt was settled as failed, with the clock moved two seconds on, so that its second attempt may start, and, where the second server's store cannot keep the step that takes that settlement, the first server's store does not serve it.
fn carried_out(first: &Server, fault: Fault) -> (RunId, Vec<Job>) {
    let retried = case("thin_retried");
    if fault == Fault::StepUnreadable {
        let plant = Plant::Stepped(NotStepped::Unavailable);
        first.store.plant(Method::Step, 2, plant);
    }
    let carried = on_one_thread(async {
        let (runner, _task) = first.going();
        if fault == Fault::FireUnreadable {
            let run = first.start(&runner, &case("two_waits")).await;
            let _ = runner.idle().await.unwrap();
            return (run, Vec::new());
        }
        let run = first.start(&runner, &retried).await;
        let jobs = handed(&runner).await;
        if fault == Fault::SettleUnreadable {
            return (run, jobs);
        }
        settle_each(&runner, &retried, &jobs).await;
        let _ = runner.idle().await.unwrap();
        (run, Vec::new())
    });
    let seconds = if fault == Fault::FireUnreadable {
        30
    } else {
        2
    };
    first.move_to(first.now().later_by(Duration::from_secs(seconds)));
    carried
}

/// Holds that the line that the server says at `error` of `run` with `fault` is one, names the space and the case, and none of the run's event.
fn said_once(run: &RunId, fault: Fault) {
    let said: Vec<String> = (said_with(&run.0).into_iter())
        .filter(|(level, _)| *level == Level::Error)
        .map(|(_, line)| line)
        .collect();
    assert_eq!(said.len(), 1, "{fault:?}: {said:?}");
    let line = &said[0];
    assert!(
        line.contains("is set aside until a server starts"),
        "{fault:?}: {line}"
    );
    assert!(line.contains("of the space shop"), "{fault:?}: {line}");
    let words = fault.said(refused().digest.as_str());
    if fault == Fault::Refused {
        let (_, rules) = line.split_once(&words).unwrap_or_default();
        assert!(!rules.is_empty(), "{line}");
    } else {
        assert!(line.ends_with(&words), "{fault:?}: {line}");
    }
    assert!(!line.contains("cents"), "{fault:?}: {line}");
}

/// A run whose step cannot be made, or of which the store cannot read back what it holds, is set aside: it is not stepped and none of its attempts is handed out; the server says so once, at `error`, naming the run, the space and the case and nothing that the run holds; and a server that starts again goes on with the run.
///
/// Scenario: a run of the thin workflow whose refund fails twice is started, its first attempt is handed out and settled as failed, and the clock is moved two seconds on, so that its second attempt may start; a second server starts over the store with each fault in turn: the store cannot read back the run's record, its occurrences, the step that takes the settlement (which the first server's store did not serve), or the hand-out of the second attempt; the record holds a part that this build cannot read; no revision is kept under the run's revision's digest; the texts under it are another workflow's; the record names a revision that this build's check refuses, its document with no manifest, as one that an earlier build kept; or the machine is handed the run's second occurrence with no state. A worker takes from it; then a third server starts over the store with no fault, and a worker takes from it. Beside these: the first attempt is handed out and not settled, and on the second server the store cannot read back the settlement, which the worker gives twice, and the third server's worker settles it and takes, two seconds on; and a run of the two waits whose first timer has come, whose firing the second server's store cannot read back, and which the third server fires. No fault reaches the case of a step whose write cannot be made from the run's two records: the task makes the write from the record that it read and the one that the machine works out from it, and a record that a fault damages is refused before, as no record or as naming another revision.
///
/// Expected behavior:
/// - the second server keeps no write of the run, its worker is handed nothing, and each settlement given twice is answered unreadable;
/// - it says one line of the run, at `error`, which names the space and the case, a refused revision with its digest and the rules of its findings, and none of the run's event;
/// - the third server's worker is handed the run's second attempt; of the two waits, the third server fires the timer.
#[test]
fn a_run_whose_step_cannot_be_made_is_set_aside_until_a_server_starts() {
    listen();
    let faults = [
        Fault::Unreadable,
        Fault::NotARecord,
        Fault::Unkept,
        Fault::NotItsRevision,
        Fault::Refused,
        Fault::Unapplied,
        Fault::OccurrencesUnreadable,
        Fault::StepUnreadable,
        Fault::HandOutUnreadable,
        Fault::SettleUnreadable,
        Fault::FireUnreadable,
    ];
    let retried = case("thin_retried");
    for fault in faults {
        let first = Server::new();
        let (run, held) = carried_out(&first, fault);
        let kept = first.store.written().len();
        let second = with(&first, fault);
        let jobs = on_one_thread(async {
            let (runner, _task) = second.going();
            for job in &held {
                for _ in 0..2 {
                    let body = settled(&retried, job).unwrap();
                    assert_eq!(
                        runner.settle(&shop(), &body).await,
                        Err(NotAnswered::Unreadable)
                    );
                }
            }
            handed(&runner).await
        });
        assert!(jobs.is_empty(), "{fault:?}");
        assert_eq!(first.store.written().len(), kept, "{fault:?}");
        said_once(&run, fault);
        let third = first.again();
        let (jobs, fired) = on_one_thread(async {
            let (runner, _task) = third.going();
            settle_each(&runner, &retried, &held).await;
            if !held.is_empty() {
                let _ = runner.idle().await.unwrap();
                third.move_to(third.now().later_by(Duration::from_secs(2)));
            }
            let jobs = handed(&runner).await;
            let fired = (third.store.written().into_iter())
                .filter(|written| written.method == Method::RecordFired && written.run == run);
            (jobs, fired.count())
        });
        let attempts: Vec<(&RunId, u32)> = (jobs.iter())
            .map(|job| (crate::jobs::run_of(job), job.attempt.get()))
            .collect();
        if fault == Fault::FireUnreadable {
            assert_eq!((attempts, fired), (Vec::new(), 1), "{fault:?}");
        } else {
            assert_eq!(attempts, vec![(&run, 2)], "{fault:?}");
        }
    }
}

/// Returns the two runs of the thin workflow whose refund fails twice that `first` carries out, the first started, handed out and settled as failed, so that its second attempt is ready a second and a half on, and the second started two seconds on, so that its first attempt is ready after the first run's second; with the clock moved a second further.
fn two_ready(first: &Server) -> (RunId, RunId) {
    let retried = case("thin_retried");
    let runs = on_one_thread(async {
        let (runner, _task) = first.going();
        let earlier = first.start(&runner, &retried).await;
        settle_each(&runner, &retried, &handed(&runner).await).await;
        let _ = runner.idle().await.unwrap();
        first.move_to(first.now().later_by(Duration::from_secs(2)));
        let later = first.start(&runner, &retried).await;
        let _ = runner.idle().await.unwrap();
        (earlier, later)
    });
    first.move_to(first.now().later_by(Duration::from_secs(1)));
    runs
}

/// Returns the runs of the jobs that a `take` of one job, held for no time, is handed on `server`, once its task is idle, and the lines said at `error` of `run` before it takes.
fn taken_by_one(server: &Server, run: &RunId) -> (Vec<RunId>, usize) {
    on_one_thread(async {
        let (runner, _task) = server.going();
        let _ = runner.idle().await.unwrap();
        let said = set_aside(run);
        let reply = runner.take(&shop(), &take_of(None, 1)).await.unwrap();
        let runs = (reply.jobs.iter()).map(|job| crate::jobs::run_of(job).clone());
        (runs.collect(), said)
    })
}

/// Returns how many lines the server said at `error` that `run` is set aside.
fn set_aside(run: &RunId) -> usize {
    (said_with(&run.0).iter())
        .filter(|(level, line)| *level == Level::Error && line.contains("is set aside"))
        .count()
}

/// A run that is set aside takes no place in a `take`: another run's attempt is handed out in its stead, though the set-aside run's waited longer.
///
/// Scenario: two runs of the thin workflow whose refund fails twice, the first's second attempt ready before the second's first; a second server starts over the store, whose record of the first run it cannot read as a record, so it sets that run aside as it starts; a worker takes one job, with no wait.
///
/// Expected behavior:
/// - the first run is set aside before the worker takes, and the worker is handed the second run's attempt.
#[test]
fn a_run_set_aside_takes_no_place_in_a_take() {
    listen();
    let first = Server::new();
    let (earlier, later) = two_ready(&first);
    let second = with(&first, Fault::NotARecord);
    assert_eq!(taken_by_one(&second, &earlier), (vec![later], 1));
}

/// A run that a `take` sets aside, as the store cannot read back its hand-out, takes no place in that `take` either: the store is asked again, leaving that run out.
///
/// Scenario: two runs of the thin workflow whose refund fails twice, the first's second attempt ready before the second's first; a second server starts over the store, which cannot read back what it holds of a run at its first hand-out; a worker takes one job, with no wait.
///
/// Expected behavior:
/// - the first run is not set aside before the worker takes and is set aside once after, and the worker is handed the second run's attempt.
#[test]
fn a_run_that_a_take_sets_aside_takes_no_place_in_it() {
    listen();
    let first = Server::new();
    let (earlier, later) = two_ready(&first);
    let second = with(&first, Fault::HandOutUnreadable);
    assert_eq!(taken_by_one(&second, &earlier), (vec![later], 0));
    assert_eq!(set_aside(&earlier), 1);
}

/// A run whose record does not hold, as waiting to be handed out, an attempt that the store keeps as ready is set aside as a `take` meets it (local §7), and takes no place in it: the store is asked again, leaving that run out.
///
/// Scenario: two runs of the thin workflow whose refund fails twice, the first's second attempt ready before the second's first; a second server starts over the store, which reads the first run's record with no part of a firing; a worker takes one job, with no wait.
///
/// Expected behavior:
/// - the first run is not set aside before the worker takes, and the worker is handed the second run's attempt;
/// - the server says one line of the first run, at `error`, which names the space and that its record does not agree with the attempts that the store keeps of it.
#[test]
fn a_run_whose_record_does_not_agree_with_its_attempts_is_set_aside() {
    listen();
    let first = Server::new();
    let (earlier, later) = two_ready(&first);
    let second = with(&first, Fault::NotItsAttempts);
    assert_eq!(taken_by_one(&second, &earlier), (vec![later], 0));
    said_once(&earlier, Fault::NotItsAttempts);
}

/// A `settle` of an attempt of a run that is set aside is answered unreadable, and nothing of it is recorded, though the attempt's limits came: no limit of such a run is settled until a server starts and tries again (local §7). A `beat` of the attempt is answered as the store answers it: `stop`, its limits having come.
///
/// Scenario: a run of the thin workflow whose refund fails twice is started and its first attempt handed out; a second server starts over the store, which cannot read back what it holds of the run as it reads its occurrences, so that it sets the run aside; its clock is then moved an hour on, past the attempt's 90 seconds with no beat and its deadline, and the worker beats the attempt and settles it as failed.
///
/// Expected behavior:
/// - the run is said once as set aside; the beat is answered `stop`, and the settle unreadable;
/// - the second server keeps no write.
#[test]
fn a_settle_of_an_attempt_of_a_run_set_aside_is_unreadable() {
    listen();
    let retried = case("thin_retried");
    let first = Server::new();
    let (run, job) = on_one_thread(async {
        let (runner, _task) = first.going();
        let run = first.start(&runner, &retried).await;
        (run, handed(&runner).await.remove(0))
    });
    let kept = first.store.written().len();
    let second = with(&first, Fault::OccurrencesUnreadable);
    let (stopped, answer) = on_one_thread(async {
        let (runner, _task) = second.going();
        let _ = runner.idle().await.unwrap();
        second.move_to(second.now().later_by(Duration::from_hours(1)));
        let stopped = beat(&runner, &job.key, job.attempt).await;
        let body = settled(&retried, &job).unwrap();
        (stopped, runner.settle(&shop(), &body).await)
    });
    assert_eq!(set_aside(&run), 1);
    assert_eq!(stopped, Ok(BeatVerdict::Stop));
    assert_eq!(answer, Err(NotAnswered::Unreadable));
    assert_eq!(first.store.written().len(), kept);
}
