// SPDX-License-Identifier: Apache-2.0
//! The lock file of the kinds that a worker carries (manifest §5), held to the schema of a lock file, to the check, and to its pin.

use check::{check_lock_file, parse};
use kinegraph_sdk::{NotCarried, Worker, effect};
use serde_json::Value;

use crate::shop::{Receipt, order, refund, refunds};

/// The schema that every lock file passes.
const SCHEMA: &str = include_str!("../../../../../contracts/schemas/lock.v1.json");

/// The lock file of a worker that carries the example kind alone, as a program writes it, ended by its line feed, as it was written when it was pinned, byte for byte.
const PINNED: &[u8] = include_bytes!("refund.lock.json");

/// Returns a kind of the example's handler and example, of the kind and version given.
fn named(kind: &str) -> kinegraph_sdk::Effect<crate::shop::Refund, Receipt> {
    effect(kind, "Refund an order.", refunds).example(
        order(),
        Receipt {
            refund_id: "r1".to_owned(),
        },
    )
}

/// The lock file of the example kind is written byte for byte as its pin holds it, and passes its schema and the check.
///
/// Scenario: a worker that carries `shop.refund@1` alone gives the lock file of its kinds.
///
/// Expected behavior:
/// - the lock file, ended by a line feed, is the pinned text, byte for byte;
/// - its one kind is the kind's manifest as the kind writes it;
/// - it passes `contracts/schemas/lock.v1.json`, and the check takes it.
#[test]
fn the_example_kinds_lock_file_is_written_as_it_was_pinned() {
    let kind = refund();

    let written = Worker::default().carry(refund()).lock_file().unwrap();

    assert_eq!(format!("{written}\n").as_bytes(), PINNED);
    assert_eq!(
        written,
        format!("{{\"lock\":1,\"kinds\":[{}]}}", kind.manifest().unwrap())
    );
    let schema: Value = serde_json::from_str(SCHEMA).unwrap();
    assert!(
        jsonschema::validator_for(&schema)
            .unwrap()
            .is_valid(&serde_json::from_str(&written).unwrap())
    );
    check_lock_file(&parse(&written, None).unwrap()).unwrap();
}

/// A lock file lists its kinds by kind and then by version, each compared as text, whatever order the worker carries them in.
///
/// Scenario: a worker carries `shop.refund@2`, `shop.fee@1`, `shop.refund@10` and `shop.refund@1`, in that order.
///
/// Expected behavior:
/// - the lock file lists `shop.fee@1`, `shop.refund@1`, `shop.refund@10` and `shop.refund@2`;
/// - the check takes it.
#[test]
fn a_lock_file_lists_its_kinds_by_kind_and_then_by_version() {
    let worker = ([
        "shop.refund@2",
        "shop.fee@1",
        "shop.refund@10",
        "shop.refund@1",
    ]
    .into_iter())
    .fold(Worker::default(), |worker, kind| worker.carry(named(kind)));

    let written = worker.lock_file().unwrap();

    let listed: Value = serde_json::from_str(&written).unwrap();
    let kinds: Vec<String> = (listed["kinds"].as_array().unwrap().iter())
        .map(|kind| {
            format!(
                "{}@{}",
                kind["kind"].as_str().unwrap(),
                kind["version"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "shop.fee@1",
            "shop.refund@1",
            "shop.refund@10",
            "shop.refund@2"
        ]
    );
    check_lock_file(&parse(&written, None).unwrap()).unwrap();
}

/// A worker that carries two kinds of one kind and version, or a kind of no manifest, gives no lock file, and says why.
///
/// Scenario: one worker carries `shop.refund@1` twice, beside `shop.fee@1`; another carries a kind whose text has no version.
///
/// Expected behavior:
/// - the first is refused as carrying `shop.refund@1` twice, which it says;
/// - the second is refused by the kind's own refusal.
#[test]
fn a_worker_of_no_lock_file_gives_none_and_says_why() {
    let twice = Worker::default()
        .carry(named("shop.refund@1"))
        .carry(named("shop.fee@1"))
        .carry(named("shop.refund@1"));
    let unversioned = Worker::default().carry(named("shop.refund"));

    let refused = twice.lock_file().unwrap_err();

    assert_eq!(
        refused,
        NotCarried::Twice {
            kind: "shop.refund@1".to_owned()
        }
    );
    assert!(
        refused
            .to_string()
            .starts_with("`shop.refund@1` is carried by two handlers: ")
    );
    let NotCarried::NotAnEffect(unversioned) = unversioned.lock_file().unwrap_err() else {
        panic!("a kind with no version is refused as a kind of no manifest");
    };
    assert!(
        unversioned
            .to_string()
            .starts_with("shop.refund: a kind is written as a node writes it")
    );
}
