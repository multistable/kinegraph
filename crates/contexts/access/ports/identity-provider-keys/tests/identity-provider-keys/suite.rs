// SPDX-License-Identifier: Apache-2.0
//! The suite catches an adapter that gives another answer than the port's, and one whose proof carries an instant of before its keys were read, or of before it was asked.

use std::cell::Cell;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use at_once::at_once;
use kinegraph_identity_provider_keys::{Arranged, Asked, Broken, suite};
use kinegraph_principals::{Algorithm, Proof, Signed};

use crate::answering::Answering;

/// Returns the instant that the adapter's clock reaches as its keys are read.
fn read() -> SystemTime {
    UNIX_EPOCH + Duration::from_hours(500_000)
}

/// Returns the instant to which the adapter's clock is moved on while its keys stay held.
fn later() -> SystemTime {
    read() + Duration::from_mins(50)
}

/// Returns what is signed for the identity provider `prefix`: a signature that is the word `signed`.
fn signed(prefix: &str) -> Signed {
    Signed {
        prefix: prefix.parse().unwrap(),
        kid: "first".to_owned(),
        algorithm: Algorithm::Es256,
        bytes: b"bytes".to_vec(),
        signature: b"signed".to_vec(),
    }
}

/// Answers, as its clock stands at `at`, as an adapter that keeps to the port does, of an identity provider `ci` whose one key is `first`, on the curve P-256, and signed `bytes`; the keys of any other cannot be read.
fn keeping(asked: &Signed, at: SystemTime) -> Proof {
    if asked.prefix.as_str() != "ci" {
        Proof::Unread
    } else if asked.kid != "first" {
        Proof::NoSuchKey
    } else if *asked == signed("ci") {
        Proof::Proved { at }
    } else {
        Proof::NotProved
    }
}

/// Answers as [`keeping`] does of what `change` makes of `asked`.
fn keeping_of(asked: &Signed, at: SystemTime, change: fn(&mut Signed)) -> Proof {
    let mut asked = asked.clone();
    change(&mut asked);
    keeping(&asked, at)
}

/// What an adapter answers by: what it is asked, and the instant at which its clock stands then.
type Answer = fn(&Signed, SystemTime) -> Proof;

/// Returns what the suite finds of an adapter that answers by `answer`, and whose clock stands at [`read`], since its keys were read, until the suite moves it on to [`later`].
fn held(answer: Answer) -> Option<Result<(), Broken>> {
    let clock = Cell::new(read());
    let adapter = Answering(|asked: &Signed| answer(asked, clock.get()));
    let arranged = Arranged {
        signed: signed("ci"),
        read: read(),
        unreadable: signed("gone"),
    };
    at_once(suite(&adapter, &arranged, || {
        clock.set(later());
        clock.get()
    }))
}

/// An adapter that keeps to the port passes.
///
/// Scenario: the suite is run over an adapter that proves what its key signed at the instant at which it found the signature to be the key's, and answers the port's answer of each other.
///
/// Expected behavior:
/// - it passes.
#[test]
fn an_adapter_that_keeps_to_the_port_passes() {
    assert_eq!(held(keeping), Some(Ok(())));
}

/// An adapter that answers one question otherwise than the port is caught at that question.
///
/// Scenario: the suite is run over adapters that keep to the port but for one answer each: one proves nothing; one looks at no bytes, one at no signature and one at no algorithm; one says of a `kid` that is not held that it does not prove; and one says of keys that cannot be read that they hold no such key.
///
/// Expected behavior:
/// - each breaks `Answered`, with what it was asked there and what it answered.
#[test]
fn an_adapter_that_answers_otherwise_is_caught_at_its_answer() {
    let proved = Proof::Proved { at: later() };
    let rows: [(Answer, Asked, Proof); 6] = [
        (|_, _| Proof::Unread, Asked::Signed, Proof::Unread),
        (
            |asked, at| keeping_of(asked, at, |asked| asked.bytes = b"bytes".to_vec()),
            Asked::OtherBytes,
            proved,
        ),
        (
            |asked, at| keeping_of(asked, at, |asked| asked.signature = b"signed".to_vec()),
            Asked::OtherSignature,
            proved,
        ),
        (
            |asked, at| keeping_of(asked, at, |asked| asked.algorithm = Algorithm::Es256),
            Asked::OtherAlgorithm,
            proved,
        ),
        (
            |asked, at| match keeping(asked, at) {
                Proof::NoSuchKey => Proof::NotProved,
                other @ (Proof::Proved { at: _ } | Proof::NotProved | Proof::Unread) => other,
            },
            Asked::OtherKid,
            Proof::NotProved,
        ),
        (
            |asked, at| match keeping(asked, at) {
                Proof::Unread => Proof::NoSuchKey,
                other @ (Proof::Proved { at: _ } | Proof::NotProved | Proof::NoSuchKey) => other,
            },
            Asked::Unreadable,
            Proof::NoSuchKey,
        ),
    ];

    for (answer, asked, proof) in rows {
        assert_eq!(
            held(answer),
            Some(Err(Broken::Answered { asked, proof })),
            "{asked:?}"
        );
    }
}

/// An adapter that proves at the instant of its caller's question, and not at the one after its keys were read, is caught: a credential that ended while they were read would be taken.
///
/// Scenario: the suite is run over an adapter whose proof carries the instant a second before the one that its clock reached as its keys were read.
///
/// Expected behavior:
/// - it breaks `Early`, with both instants.
#[test]
fn a_proof_of_before_the_keys_were_read_is_caught() {
    let second = Duration::from_secs(1);

    let held = held(|asked, at| keeping(asked, at - Duration::from_secs(1)));

    assert_eq!(
        held,
        Some(Err(Broken::Early {
            at: read() - second,
            reached: read(),
        }))
    );
}

/// An adapter that gives each proof the instant at which it read its keys is caught: a credential that ended since would be taken for as long as they are held.
///
/// Scenario: the suite is run over an adapter that proves what its key signed at the instant at which its keys were read, wherever its clock stands.
///
/// Expected behavior:
/// - it breaks `Early` once its clock was moved on, with the instant of the reading and the one that the clock had reached.
#[test]
fn a_proof_that_carries_the_instant_of_the_keys_reading_is_caught() {
    assert_eq!(
        held(|asked, _| keeping(asked, read())),
        Some(Err(Broken::Early {
            at: read(),
            reached: later(),
        }))
    );
}
