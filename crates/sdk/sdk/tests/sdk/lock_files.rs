// SPDX-License-Identifier: Apache-2.0
//! The lock file of the kinds that a worker carries (manifest §5), held to the schema of a lock file, to the check, and to its pin.
//!
//! The pin is the Python package's twin, `python/kinegraph/tests/refund.lock.json`, and differs from it in three ways, each for its reason:
//! - an example's `with` is the configuration written whole, as serde writes it, where Python's holds the fields given alone, so that Rust's holds `"note": ""`;
//! - a schema holds the format of an integer that its type gives, such as `uint32`, which schemars writes and Pydantic does not;
//! - a schema's keys stand in the order that each generator writes them.

use kinegraph_sdk::{NotCarried, Worker, effect};
use serde_json::Value;

use crate::aids::held::locks;
use crate::shop::{Receipt, order, refund, refunds};

/// The lock file of a worker that carries the example kind alone, as a program writes it, ended by its line feed, as it was written when it was pinned.
const PINNED: &str = include_str!("refund.lock.json");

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
/// - the lock file, ended by a line feed, is the pinned text;
/// - its one kind is the kind's manifest as the kind writes it;
/// - it passes `contracts/schemas/lock.v1.json`, and the check takes it.
#[test]
fn the_example_kinds_lock_file_is_written_as_it_was_pinned() {
    let kind = refund();

    let written = Worker::default().carry(refund()).lock_file().unwrap();

    assert_eq!(
        format!("{written}\n"),
        PINNED,
        "the example kind's lock file is not its pin: where the change means it, write the lock file on the left, ended by a line feed, to `crates/sdk/sdk/tests/sdk/refund.lock.json`"
    );
    assert_eq!(
        written,
        format!("{{\"lock\":1,\"kinds\":[{}]}}", kind.manifest().unwrap())
    );
    locks(&written);
}

/// A lock file lists its kinds by kind and then by version, each compared as text, whatever order the worker carries them in.
///
/// Scenario: a worker carries `shop.refund@2`, `shop.fee@1`, `shop.refund@10` and `shop.refund@1`, in that order.
///
/// Expected behavior:
/// - the lock file lists `shop.fee@1`, `shop.refund@1`, `shop.refund@10` and `shop.refund@2`;
/// - it passes `contracts/schemas/lock.v1.json`, and the check takes it.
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
    locks(&written);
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
