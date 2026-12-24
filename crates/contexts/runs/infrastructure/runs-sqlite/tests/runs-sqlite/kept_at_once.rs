// SPDX-License-Identifier: Apache-2.0
//! Finding the run that a start's key names and keeping the start are made in one transaction: a start that another makes from inside it is never made between the two, and of two kept at once with one key, through two connections to one database, one is kept and the other is answered with its run. Two writes of one run at once are each made whole, by the ordered rule.

use std::ops::RangeInclusive;
use std::path::Path;
use std::time::Duration;

use at_once::at_once;
use kept_runs::{Keep, KeptParts, KeptRuns, NotKept};
use kinegraph_runs_sqlite::Tables;
use runs::RunId;

use crate::files::{connection, database};
use crate::made::{key, orders, part, shop, start, write};
use crate::racing::{inside, raced};
use crate::shared::PATIENT;

/// The counts of the instructions that SQLite runs on a starter's connection after which another starts from inside the start: from its first instruction to past its last.
const INSTRUCTIONS: RangeInclusive<usize> = 1..=200;

/// Returns how many rows the table `table` of the database at `path` holds.
fn rows(path: &Path, table: &str) -> i64 {
    connection(path, PATIENT)
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
}

/// Two starts kept at once with one key make one run, and the other is answered with it.
///
/// Scenario: a third connection holds the write lock of a new database while two adapters, each with its own connection to it, each keep a start of `orders` with the key `order-42` in `shop`, of the runs `a` and `b`, on two threads; once each waits for the lock, the third lets it go.
///
/// Expected behavior:
/// - one is kept, and the other is answered with the run that was kept;
/// - the database holds one run, one key and one `started`, and the key names the run that was kept.
#[test]
fn of_two_started_at_once_with_one_key_one_is_kept_and_the_other_named() {
    let path = database("one-key");
    let starting = |run: &'static str| {
        move |tables: &Tables| at_once(tables.start(&shop(), &start(run, Some("order-42"))))
    };

    let answers = raced(&path, Tables::new, starting("a"), starting("b"));

    let kept = match answers {
        (Some(Ok(Keep::Kept)), Some(Ok(Keep::Named(named)))) if named.0 == "a" => "a",
        (Some(Ok(Keep::Named(named))), Some(Ok(Keep::Kept))) if named.0 == "b" => "b",
        answers => panic!("not one kept and one named: {answers:?}"),
    };
    let named = at_once(Tables::new(connection(&path, PATIENT)).named(
        &shop(),
        &orders(),
        &key("order-42"),
    ));
    assert_eq!(
        (
            rows(&path, "runs_records"),
            rows(&path, "runs_keys"),
            rows(&path, "runs_started"),
            named
        ),
        (1, 1, 1, Some(Ok(Some(RunId(kept.to_owned())))))
    );
}

/// Two starts kept at once with two keys are both kept.
///
/// Scenario: as two starts at once with one key, but with the keys `order-42` and `order-43`.
///
/// Expected behavior:
/// - both are kept, and the database holds two runs and two keys.
#[test]
fn of_two_started_at_once_with_two_keys_both_are_kept() {
    let path = database("two-keys");
    let starting = |run: &'static str, key: &'static str| {
        move |tables: &Tables| at_once(tables.start(&shop(), &start(run, Some(key))))
    };

    let answers = raced(
        &path,
        Tables::new,
        starting("a", "order-42"),
        starting("b", "order-43"),
    );

    assert_eq!(
        (
            answers,
            rows(&path, "runs_records"),
            rows(&path, "runs_keys")
        ),
        ((Some(Ok(Keep::Kept)), Some(Ok(Keep::Kept))), 2, 2)
    );
}

/// Two writes of one run at once are each made whole, and the record is as the ordered rule leaves it, whichever was made first.
///
/// Scenario: the run `a` is kept; then, while a third connection holds the write lock, two adapters each write it on two threads: the write numbered 2, which changes the run's own fields and the token `t` at 2, and the write numbered 3, which changes the run's own fields and the firing `pay []` at 3.
///
/// Expected behavior:
/// - both are answered as made;
/// - the record is numbered 3, with the firing and the run's own fields of the write numbered 3; and with the token of the write numbered 2 where that one was made first, or without it where it came after the write numbered 3, which leaves it changing nothing.
#[test]
fn two_writes_of_one_run_at_once_end_as_the_ordered_rule_says() {
    let path = database("two-writes");
    at_once(Tables::new(connection(&path, PATIENT)).start(&shop(), &start("a", None)))
        .unwrap()
        .unwrap();
    let (two, three) = (
        write(2, vec![part("run", "", "", 2), part("tokens", "t", "0", 2)]),
        write(
            3,
            vec![
                part("run", "", "", 3),
                part("firings", "pay []", "pay []", 3),
            ],
        ),
    );
    let writing = |made: runs::record::RecordWrite| {
        move |tables: &Tables| at_once(tables.write(&shop(), &RunId("a".to_owned()), &made))
    };

    let answers = raced(&path, Tables::new, writing(two), writing(three));

    let record = at_once(Tables::new(connection(&path, PATIENT)).parts(
        &shop(),
        &RunId("a".to_owned()),
        None,
    ));
    let numbered_3 = |token: Vec<runs::record::PartText>| {
        Some(Ok(Some(KeptParts {
            number: crate::made::numbered(3),
            parts: [
                vec![
                    part("firings", "pay []", "pay []", 3),
                    part("run", "", "", 3),
                ],
                token,
            ]
            .concat(),
        })))
    };
    assert_eq!(answers, (Some(Ok(())), Some(Ok(()))));
    assert!(
        [
            numbered_3(vec![part("tokens", "t", "0", 2)]),
            numbered_3(Vec::new())
        ]
        .contains(&record),
        "{record:?}"
    );
}

/// What one count of `a_start_finds_and_keeps_in_one_transaction` found: the count, the first start's answer, the other's where it was made, and how many keys the database then holds.
type Found = (
    usize,
    Option<Result<Keep, NotKept>>,
    Option<Result<Keep, NotKept>>,
    i64,
);

/// A start finds the run that its key names and keeps in one transaction, so that a start made from inside it lands before it or is refused, and never between the two.
///
/// Scenario: for each count of `INSTRUCTIONS`, on a new database, an adapter keeps a start of the run `a` with the key `order-42`; once its connection has run that many of SQLite's instructions, another adapter, through a connection of its own that waits for no lock, keeps a start of the run `b` with the same key, from inside the first's start, and its answer is kept beside the count.
///
/// Expected behavior:
/// - at each count, the first is kept, or is answered with `b` where the other's start landed before its transaction began; it is never unavailable, as it would be where the other kept the key between its finding and its keeping;
/// - the database then holds one key;
/// - at some count the other was answered as unavailable while the first was kept: it was made inside the first's transaction, and found the write lock held;
/// - at the last count the other was never made, so the counts run past the start's last instruction.
#[test]
fn a_start_finds_and_keeps_in_one_transaction() {
    let counted: Vec<Found> = INSTRUCTIONS
        .map(|at| {
            let path = database(&format!("found-{at}"));
            let other = Tables::new(connection(&path, Duration::ZERO));
            let mut own = connection(&path, PATIENT);
            let answered = inside(&mut own, at, move || {
                at_once(other.start(&shop(), &start("b", Some("order-42"))))
            });
            let answer = at_once(Tables::new(own).start(&shop(), &start("a", Some("order-42"))));
            let other = answered.answered();
            (at, answer, other, rows(&path, "runs_keys"))
        })
        .collect();

    let named_b = Keep::Named(RunId("b".to_owned()));
    let torn: Vec<_> = (counted.iter())
        .filter(|(_, answer, _, keys)| {
            let in_one =
                matches!(answer, Some(Ok(keep)) if *keep == Keep::Kept || *keep == named_b);
            !in_one || *keys != 1
        })
        .collect();
    assert_eq!(torn, Vec::<&Found>::new());
    let refused_inside: Vec<_> = (counted.iter())
        .filter(|(_, answer, other, _)| {
            *answer == Some(Ok(Keep::Kept)) && *other == Some(Err(NotKept::Unavailable))
        })
        .map(|(at, _, _, _)| *at)
        .collect();
    assert_ne!(refused_inside, Vec::<usize>::new(), "{counted:?}");
    assert_eq!(
        counted.last().map(|(_, _, other, _)| other.clone()),
        Some(None),
        "INSTRUCTIONS ends before the start's last instruction: raise it"
    );
}
