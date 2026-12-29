// SPDX-License-Identifier: Apache-2.0
//! Comparing a deployment's `after` with the space's last number and keeping it are one step: a keep that another makes from inside it is never made between the two, and of two kept at once over one `after`, through two connections to one database, one is kept and the other has moved.

use std::num::NonZeroU32;
use std::ops::RangeInclusive;
use std::time::Duration;

use access::Space;
use at_once::at_once;
use kept_deployments::{KeptDeployments, NotKept};
use kinegraph_releases_sqlite::Tables;

use crate::files::{connection, database};
use crate::kept::{over, revision};
use crate::racing::{inside, raced};
use crate::shared::PATIENT;

/// The counts of SQLite's steps on a keeper's connection after which another keeps from inside the keep: from its first step to past its last, the keep of one revision whole; the test's last assertion says where the keep runs past them.
const STEPS: RangeInclusive<usize> = 1..=300;

/// Two deployments kept at once over one `after` make one deployment.
///
/// Scenario: a third connection holds the write lock of a new database while two adapters, each with its own connection to it, each keep a deployment over none in one space, on two threads; once each waits for the lock, or has answered, the third lets it go. A keeper that is answered busy tries again once another has let go of the lock, as `LetGo` counts them.
///
/// Expected behavior:
/// - one is kept as the space's first, and the other is answered as moved;
/// - the space then has one deployment, its last numbered 1, and one live revision.
#[test]
fn of_two_kept_at_once_over_one_number_one_is_kept_and_the_other_has_moved() {
    let path = database("one-step");
    let space: Space = "shop".parse().unwrap();
    let keeping = |byte| {
        let space = space.clone();
        let made = revision("orders", byte, "{}", &[]);
        move |tables: &Tables| at_once(tables.keep(&space, &over(0, &[&made])))
    };

    let (one, other) = raced(&path, Tables::new, keeping(1), keeping(2));
    let answers = [one, other];

    let first = Some(Ok(NonZeroU32::MIN));
    let moved = Some(Err(NotKept::Moved));
    assert_eq!(
        (
            answers.iter().filter(|&answer| *answer == first).count(),
            answers.iter().filter(|&answer| *answer == moved).count(),
        ),
        (1, 1),
        "{answers:?}"
    );
    let kept = connection(&path, PATIENT);
    let deployments: i64 = kept
        .query_row("SELECT count(*) FROM releases_deployments", [], |row| {
            row.get(0)
        })
        .unwrap();
    let live = at_once(Tables::new(kept).live(&space)).unwrap().unwrap();
    assert_eq!(
        (deployments, live.last, live.revisions.len()),
        (1, Some(NonZeroU32::MIN), 1)
    );
}

/// What one count of `a_keep_compares_and_keeps_in_one_transaction` found: the count, the first keep's answer, the other's where it was made, and how many deployments the space then has.
type Found = (
    usize,
    Option<Result<NonZeroU32, NotKept>>,
    Option<Result<NonZeroU32, NotKept>>,
    i64,
);

/// A keep compares and keeps in one transaction, so that a keep made from inside it lands before it or is refused, and never between the two.
///
/// Scenario: for each count of `STEPS`, on a new database, an adapter keeps a deployment over none in one space; once its connection has run that many of SQLite's steps, another adapter, through a connection of its own that waits for no lock, keeps another deployment over none in the same space, from inside the first's keep, and its answer is kept beside the count.
///
/// Expected behavior:
/// - at each count, the first is kept as the space's first deployment, or is answered as moved where the other's keep landed before its transaction began; it is never unavailable, as it would be where the other kept between its compare and its keep;
/// - the space then has one deployment;
/// - at some count the other was answered as unavailable while the first was kept: it was made inside the first's transaction, and found the write lock held;
/// - at the last count the other was never made, so the counts run past the keep's last step.
#[test]
fn a_keep_compares_and_keeps_in_one_transaction() {
    let space: Space = "shop".parse().unwrap();
    let counted: Vec<_> = STEPS
        .map(|at| {
            let path = database(&format!("compared-{at}"));
            let mut own = connection(&path, PATIENT);
            let other = Tables::new(connection(&path, Duration::ZERO));
            let (space_inside, made) = (
                space.clone(),
                over(0, &[&revision("refunds", 2, "{}", &[])]),
            );
            let inside = inside(&mut own, at, move || {
                at_once(other.keep(&space_inside, &made))
            });
            let answer = at_once(
                Tables::new(own).keep(&space, &over(0, &[&revision("orders", 1, "{}", &[])])),
            );
            let deployments: i64 = connection(&path, PATIENT)
                .query_row("SELECT count(*) FROM releases_deployments", [], |row| {
                    row.get(0)
                })
                .unwrap();
            (at, answer, inside.answered(), deployments)
        })
        .collect();

    let torn: Vec<_> = (counted.iter())
        .filter(|(_, answer, _, deployments)| {
            let kept = matches!(answer, Some(Ok(NonZeroU32::MIN) | Err(NotKept::Moved)));
            !kept || *deployments != 1
        })
        .collect();
    assert_eq!(torn, Vec::<&Found>::new());
    let refused_inside: Vec<_> = (counted.iter())
        .filter(|(_, answer, other, _)| {
            *answer == Some(Ok(NonZeroU32::MIN)) && *other == Some(Err(NotKept::Unavailable))
        })
        .map(|(at, _, _, _)| *at)
        .collect();
    assert_ne!(refused_inside, Vec::<usize>::new(), "{counted:?}");
    assert_eq!(
        counted.last().map(|(_, _, other, _)| *other),
        Some(None),
        "STEPS ends before the keep's last step: raise it"
    );
}
