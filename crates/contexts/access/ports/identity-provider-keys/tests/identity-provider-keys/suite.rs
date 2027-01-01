// SPDX-License-Identifier: Apache-2.0
//! The suite catches an adapter that gives another answer than the port's, and one whose proof carries another instant than the one at which it was found: of before its keys were read, of before it was asked, or that its clock has not reached.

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

/// Returns what the key `kid` signed by `algorithm` for the identity provider `prefix`: its signature is the key's `kid`.
fn signed(prefix: &str, kid: &str, algorithm: Algorithm) -> Signed {
    Signed {
        prefix: prefix.parse().unwrap(),
        kid: kid.to_owned(),
        algorithm,
        bytes: b"bytes".to_vec(),
        signature: kid.as_bytes().to_vec(),
    }
}

/// Answers, as its clock stands at `at`, as an adapter that keeps to the port does, of two identity providers with a key each, which signed `bytes`: `ci`, whose key is `first`, on the curve P-256, and `other`, whose key is `second`, an RSA key. It can read the keys of no other.
fn keeping(asked: &Signed, at: SystemTime) -> Proof {
    let prefix = asked.prefix.as_str();
    let (kid, algorithm) = match prefix {
        "ci" => ("first", Algorithm::Es256),
        "other" => ("second", Algorithm::Rs256),
        _ => return Proof::Unread,
    };
    if asked.kid != kid {
        Proof::NoSuchKey
    } else if *asked == signed(prefix, kid, algorithm) {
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

/// Answers `proof` of the identity provider `prefix`, and of each other as [`keeping`] does.
fn but_of(prefix: &str, proof: Proof, asked: &Signed, at: SystemTime) -> Proof {
    if asked.prefix.as_str() == prefix {
        proof
    } else {
        keeping(asked, at)
    }
}

/// Answers that nothing signed by `algorithm` is proved, and each other question as [`keeping`] does.
fn but_by(algorithm: Algorithm, asked: &Signed, at: SystemTime) -> Proof {
    if asked.algorithm == algorithm {
        Proof::NotProved
    } else {
        keeping(asked, at)
    }
}

/// What an adapter answers by: what it is asked, and the instant at which its clock stands then.
type Answer = fn(&Signed, SystemTime) -> Proof;

/// Returns what the suite finds of an adapter that answers by `answer`, and whose clock stands at [`read`], since its keys were read, until the suite moves it on to [`later`].
fn held(answer: Answer) -> Option<Result<(), Broken>> {
    let clock = Cell::new(read());
    let adapter = Answering(|asked: &Signed| answer(asked, clock.get()));
    let arranged = Arranged {
        signed: signed("ci", "first", Algorithm::Es256),
        read: read(),
        other: signed("other", "second", Algorithm::Rs256),
        unreadable: signed("gone", "first", Algorithm::Es256),
    };
    at_once(suite(&adapter, &arranged, || {
        clock.set(later());
        clock.get()
    }))
}

/// An adapter that keeps to the port passes.
///
/// Scenario: the suite is run over an adapter that proves what a key of each of two identity providers signed, at the instant at which it found the signature to be the key's, and answers the port's answer of each other.
///
/// Expected behavior:
/// - it passes.
#[test]
fn an_adapter_that_keeps_to_the_port_passes() {
    assert_eq!(held(keeping), Some(Ok(())));
}

/// An adapter that answers one question otherwise than the port is caught at that question.
///
/// Scenario: the suite is run over adapters that keep to the port but for one answer each: one proves nothing, and one nothing of the other identity provider; one looks at no bytes, one at no signature and one at no algorithm; one says of a `kid` that is not held that it does not prove; one looks a `kid` up among the keys of both identity providers; one says of keys that cannot be read that they hold no such key, and one says it of an identity provider that it does not know.
///
/// Expected behavior:
/// - each breaks `Answered`, with what it was asked there and what it answered.
#[test]
fn an_adapter_that_answers_otherwise_is_caught_at_its_answer() {
    let proved = Proof::Proved { at: later() };
    let rows: [(Answer, Asked, Proof); 9] = [
        (|_, _| Proof::Unread, Asked::Signed, Proof::Unread),
        (
            |asked, at| but_of("other", Proof::Unread, asked, at),
            Asked::Other,
            Proof::Unread,
        ),
        (
            |asked, at| keeping_of(asked, at, |asked| asked.bytes = b"bytes".to_vec()),
            Asked::OtherBytes,
            proved,
        ),
        (
            |asked, at| {
                keeping_of(asked, at, |asked| {
                    asked.signature = asked.kid.as_bytes().to_vec();
                })
            },
            Asked::OtherSignature,
            proved,
        ),
        (
            |asked, at| {
                keeping_of(asked, at, |asked| {
                    if asked.kid == "first" {
                        asked.algorithm = Algorithm::Es256;
                    }
                })
            },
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
                Proof::NoSuchKey => {
                    keeping_of(asked, at, |asked| asked.prefix = "other".parse().unwrap())
                }
                other @ (Proof::Proved { at: _ } | Proof::NotProved | Proof::Unread) => other,
            },
            Asked::OtherProvider,
            proved,
        ),
        (
            |asked, at| but_of("gone", Proof::NoSuchKey, asked, at),
            Asked::Unreadable,
            Proof::NoSuchKey,
        ),
        (
            |asked, at| but_of("unknown", Proof::NoSuchKey, asked, at),
            Asked::Unknown,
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

/// An adapter that proves nothing by one of the two algorithms is caught at what was signed by it, whichever of the two it is.
///
/// Scenario: the suite is run over an adapter that keeps to the port, but for what is signed by `ES256`, as the first identity provider's key signs, of which it says that it is not proved; and over one that says so of what is signed by `RS256`, as the other's key signs.
///
/// Expected behavior:
/// - each breaks `Answered` with `NotProved`: the first at `Signed`, and the second at `Other`.
#[test]
fn an_adapter_that_proves_nothing_by_one_algorithm_is_caught() {
    let rows: [(Answer, Asked); 2] = [
        (
            |asked, at| but_by(Algorithm::Es256, asked, at),
            Asked::Signed,
        ),
        (
            |asked, at| but_by(Algorithm::Rs256, asked, at),
            Asked::Other,
        ),
    ];

    for (answer, asked) in rows {
        let proof = Proof::NotProved;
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
/// Scenario: the suite is run over an adapter that proves what the first identity provider's key signed at the instant at which its keys were read, wherever its clock stands, and keeps to the port of the other; and over one that does so of the other, and keeps to the port of the first.
///
/// Expected behavior:
/// - each breaks `Early` once its clock was moved on, with the instant of the reading and the one that the clock had reached.
#[test]
fn a_proof_that_carries_the_instant_of_the_keys_reading_is_caught() {
    let answers: [Answer; 2] = [
        |asked, at| but_of("ci", keeping(asked, read()), asked, at),
        |asked, at| but_of("other", keeping(asked, read()), asked, at),
    ];

    for answer in answers {
        assert_eq!(
            held(answer),
            Some(Err(Broken::Early {
                at: read(),
                reached: later(),
            }))
        );
    }
}

/// An adapter that gives its proof an instant that its clock has not reached is caught: a credential whose `nbf` has not come would be taken.
///
/// Scenario: the suite is run over an adapter whose proof carries the instant a second after the one at which its clock stands.
///
/// Expected behavior:
/// - it breaks `Late`, with both instants.
#[test]
fn a_proof_of_after_the_clock_s_instant_is_caught() {
    let second = Duration::from_secs(1);

    let held = held(|asked, at| keeping(asked, at + Duration::from_secs(1)));

    assert_eq!(
        held,
        Some(Err(Broken::Late {
            at: read() + second,
            reached: read(),
        }))
    );
}
