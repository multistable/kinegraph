// SPDX-License-Identifier: Apache-2.0
//! A run whose step cannot be made (local §7): it is not stepped and none of its attempts is handed out, what is recorded for it stays, the server says so once at `error`, and a server that starts again goes on with it.

use std::sync::Arc;
use std::time::Duration;

use kinegraph_deployments::Kept;
use log::Level;
use runs::RunId;
use starting::{CheckedGraphs, Waiters};

use crate::driver::{handed, settle_each};
use crate::keeping_deployments::Keeping;
use crate::kept::Plant;
use crate::moved::MovedClock;
use crate::said::{listen, said_with};
use crate::{Server, case, deploy, on_one_thread, revision, shop, workflow_of};

/// What makes a step of the run unmade on the second server.
#[derive(Clone, Copy, Debug)]
enum Fault {
    /// The store cannot read back the run's record.
    Unreadable,
    /// The run's record holds a part that this build cannot read.
    NotARecord,
    /// No revision is kept under the run's revision's digest.
    Unkept,
    /// The texts kept under the run's revision's digest are another workflow's.
    NotItsRevision,
    /// The run's record names a revision that this build's check refuses, as one that an earlier build kept: its document with no manifest.
    Refused,
    /// The run's occurrences are read without its `started`, so that the machine is handed its second occurrence first.
    Unapplied,
}

impl Fault {
    /// Returns the words that end the server's line of the case; of a refused revision, whose digest is `digest`, those before the rules' names.
    fn said(self, digest: &str) -> String {
        let said = match self {
            Self::Unreadable => "the store cannot read back what it holds of the run",
            Self::NotARecord => "its record holds a part that this build cannot read",
            Self::Unkept => "no revision is kept under its revision's digest",
            Self::NotItsRevision => {
                "its revision's texts are not the revision that they were kept as"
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
            deploy(&deployments, &shop(), &[astray]);
        }
        Fault::Refused => deploy(&deployments, &shop(), &[refused()]),
        Fault::Unreadable | Fault::NotARecord | Fault::Unapplied => {
            deploy(&deployments, &shop(), &[thin]);
        }
    }
    let server = Server {
        store: Arc::new(before.store.again()),
        deployments,
        graphs: Arc::new(CheckedGraphs::default()),
        waiters: Arc::new(Waiters::default()),
        clock: Arc::new(MovedClock::new(before.now())),
    };
    match fault {
        Fault::Unreadable => server.store.plant(
            "parts",
            1,
            Plant::PartsUnread(kept_runs::NotRead::Unreadable),
        ),
        Fault::NotARecord => server.store.plant("parts", 1, Plant::PartsDamaged),
        Fault::Unapplied => server.store.plant("occurrences", 1, Plant::StartedDropped),
        Fault::Refused => {
            let named = refused().digest;
            server
                .store
                .plant("parts", 1, Plant::RevisionNamed { was, named });
        }
        Fault::Unkept | Fault::NotItsRevision => {}
    }
    server
}

/// A run whose step cannot be made is not stepped and none of its attempts is handed out; the server says so once, at `error`, naming the run, the space and the case and nothing that the run holds; and a server that starts again goes on with the run.
///
/// Scenario: a run of the thin workflow whose refund fails twice is started, its first attempt is handed out and settled as failed, and the clock is moved two seconds on, so that its second attempt may start; a second server starts over the store with each fault in turn: the store cannot read back the run's record; the record holds a part that this build cannot read; no revision is kept under the run's revision's digest; the texts under it are another workflow's; the record names a revision that this build's check refuses, its document with no manifest, as one that an earlier build kept; or the machine is handed the run's second occurrence with no state. A worker takes from it; then a third server starts over the store with no fault, and a worker takes from it.
///
/// Expected behavior:
/// - the second server keeps no write of the run, and its worker is handed nothing;
/// - it says one line of the run, at `error`, which names the space and the case, a refused revision with its digest and the rules of its findings, and none of the run's event;
/// - the third server's worker is handed the run's second attempt.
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
    ];
    for fault in faults {
        let first = Server::new();
        let retried = case("thin_retried");
        let run = on_one_thread(async {
            let (runner, _task) = first.going();
            let run = first.start(&runner, &retried).await;
            settle_each(&runner, &retried, &handed(&runner).await).await;
            let _ = runner.idle().await.unwrap();
            run
        });
        first.move_to(first.now().later_by(Duration::from_secs(2)));
        let kept = first.store.written().len();
        let second = with(&first, fault);
        let jobs = on_one_thread(async {
            let (runner, _task) = second.going();
            handed(&runner).await
        });
        assert!(jobs.is_empty(), "{fault:?}");
        assert_eq!(first.store.written().len(), kept, "{fault:?}");
        let said = said_with(&run.0);
        assert_eq!(said.len(), 1, "{fault:?}: {said:?}");
        let (level, line) = &said[0];
        assert_eq!(*level, Level::Error, "{fault:?}");
        assert!(line.contains("of the space shop"), "{fault:?}: {line}");
        let said = fault.said(refused().digest.as_str());
        match fault {
            Fault::Refused => {
                let (_, rules) = line.split_once(&said).unwrap_or_default();
                assert!(!rules.is_empty(), "{line}");
            }
            Fault::Unreadable
            | Fault::NotARecord
            | Fault::Unkept
            | Fault::NotItsRevision
            | Fault::Unapplied => assert!(line.ends_with(&said), "{fault:?}: {line}"),
        }
        assert!(!line.contains("cents"), "{fault:?}: {line}");
        let third = first.again();
        let jobs = on_one_thread(async {
            let (runner, _task) = third.going();
            handed(&runner).await
        });
        let attempts: Vec<(&RunId, u32)> = (jobs.iter())
            .map(|job| (crate::jobs::run_of(job), job.attempt.get()))
            .collect();
        assert_eq!(attempts, vec![(&run, 2)], "{fault:?}");
    }
}
