// SPDX-License-Identifier: Apache-2.0
//! A read reads one state of the database throughout: a keep that another connection commits while it reads is read whole or not at all.

use std::collections::BTreeSet;
use std::num::NonZeroU32;
use std::ops::RangeInclusive;

use access::Space;
use at_once::at_once;
use deployments::Kept;
use kept_deployments::{KeptDeployments, NotKept};
use kinegraph_releases_sqlite::Tables;

use crate::files::{connection, database};
use crate::kept::{over, revision};
use crate::racing::{Inside, inside};
use crate::shared::PATIENT;

/// The counts of SQLite's steps on a reader's connection after which another connection keeps a deployment: from a read's first step to past its last, as the reads of three revisions run them.
const STEPS: RangeInclusive<usize> = 1..=100;

/// The revisions of the first deployment, and of the second, which another connection keeps while the adapter reads.
fn revisions() -> (Kept, [Kept; 2]) {
    (
        revision("orders", 1, "{}", &["{}"]),
        [
            revision("audit", 2, "{}", &["{}"]),
            revision("refunds", 3, "{}", &["{}"]),
        ],
    )
}

/// Returns an adapter to a new database of the test `name`'s own for the count `at`, in which the first deployment was kept in `space`, whose connection keeps the second deployment through another connection once it has run `at` of SQLite's steps; and where that keep's answer is put.
fn reader(name: &str, at: usize, space: &Space) -> (Tables, Inside<Result<NonZeroU32, NotKept>>) {
    let path = database(&format!("{name}-{at}"));
    let (first, second) = revisions();
    at_once(Tables::new(connection(&path, PATIENT)).keep(space, &over(0, &[&first])))
        .unwrap()
        .unwrap();
    let mut own = connection(&path, PATIENT);
    let second: Vec<&Kept> = second.iter().collect();
    let (other, space, second) = (
        Tables::new(connection(&path, PATIENT)),
        space.clone(),
        over(1, &second),
    );
    let written = inside(&mut own, at, move || at_once(other.keep(&space, &second)));
    (Tables::new(own), written)
}

/// The answer of the other connection that kept the second deployment.
const SECOND: Option<Result<NonZeroU32, NotKept>> = Some(Ok(NonZeroU32::MIN.saturating_add(1)));

/// What is live is read as of one deployment, whichever another connection keeps while it is read.
///
/// Scenario: for each count of `STEPS`, on a new database in which one deployment of `orders` was kept, the adapter is asked what is live; once its connection has run that many of SQLite's steps, another connection keeps a second deployment, of `audit` and `refunds`, and its answer is kept beside the count.
///
/// Expected behavior:
/// - at each count, what is live is the first deployment with its one revision, or the second with all three: never the last number of one beside the revisions of the other;
/// - each is read at some count;
/// - at some count the other connection kept the second after the read had taken its state, and the read gave the first;
/// - at the last count the other connection never kept, so the counts run past the read's last step.
#[test]
fn what_is_live_is_read_as_of_one_deployment() {
    let space: Space = "shop".parse().unwrap();
    let read: Vec<_> = STEPS
        .map(|at| {
            let (tables, written) = reader("live-of-one-state", at, &space);
            let live = at_once(tables.live(&space)).unwrap().unwrap();
            let last = live.last.map_or(0, NonZeroU32::get);
            let names: Vec<_> = (live.revisions.iter())
                .map(|kept| kept.workflow.as_str().to_owned())
                .collect();
            (at, last, names.join(" "), written.answered())
        })
        .collect();

    let torn: Vec<_> = (read.iter())
        .filter(|(_, last, names, _)| {
            !matches!(
                (last, names.as_str()),
                (1, "orders") | (2, "audit orders refunds")
            )
        })
        .collect();
    assert_eq!(torn, Vec::<&(usize, u32, String, _)>::new());
    let lasts: BTreeSet<_> = read.iter().map(|(_, last, _, _)| *last).collect();
    assert_eq!(lasts, BTreeSet::from([1, 2]));
    let kept_after_its_state: Vec<_> = (read.iter())
        .filter(|(_, last, _, other)| *last == 1 && *other == SECOND)
        .map(|(at, _, _, _)| *at)
        .collect();
    assert_ne!(kept_after_its_state, Vec::<usize>::new(), "{read:?}");
    assert_eq!(
        read.last().map(|(_, _, _, other)| *other),
        Some(None),
        "STEPS ends before the read's last step: raise it"
    );
}

/// The revisions asked for are read as of one state, whichever deployment another connection keeps while they are read.
///
/// Scenario: for each count of `STEPS`, on a new database in which one deployment of `orders` was kept, the adapter is asked for `audit`, `orders` and `refunds`, each by its digest; once its connection has run that many of SQLite's steps, another connection keeps a second deployment, of `audit` and `refunds`, and its answer is kept beside the count.
///
/// Expected behavior:
/// - at each count, the revisions read are `orders` alone, or all three: never one of the second deployment's without the other;
/// - each is read at some count;
/// - at some count the other connection kept the second after the read had taken its state, and the read gave `orders` alone;
/// - at the last count the other connection never kept, so the counts run past the read's last step.
#[test]
fn the_revisions_asked_for_are_read_as_of_one_state() {
    let space: Space = "shop".parse().unwrap();
    let (first, second) = revisions();
    let asked: BTreeSet<_> = (second.iter().chain([&first]))
        .map(|kept| (kept.workflow.clone(), kept.digest.clone()))
        .collect();
    let read: Vec<_> = STEPS
        .map(|at| {
            let (tables, written) = reader("revisions-of-one-state", at, &space);
            let found = at_once(tables.revisions(&space, &asked)).unwrap().unwrap();
            let names: Vec<_> = found
                .iter()
                .map(|kept| kept.workflow.as_str().to_owned())
                .collect();
            (at, names.join(" "), written.answered())
        })
        .collect();

    let torn: Vec<_> = (read.iter())
        .filter(|(_, names, _)| !matches!(names.as_str(), "orders" | "audit orders refunds"))
        .collect();
    assert_eq!(torn, Vec::<&(usize, String, _)>::new());
    let states: BTreeSet<_> = read.iter().map(|(_, names, _)| names.as_str()).collect();
    assert_eq!(states, BTreeSet::from(["audit orders refunds", "orders"]));
    let kept_after_its_state: Vec<_> = (read.iter())
        .filter(|(_, names, other)| names == "orders" && *other == SECOND)
        .map(|(at, _, _)| *at)
        .collect();
    assert_ne!(kept_after_its_state, Vec::<usize>::new(), "{read:?}");
    assert_eq!(
        read.last().map(|(_, _, other)| *other),
        Some(None),
        "STEPS ends before the read's last step: raise it"
    );
}
