// SPDX-License-Identifier: Apache-2.0
//! Whether an identity provider's key signed a credential: what access asks of whoever reads the identity providers' keys (principals §2.1, checks 4 and 5).
//!
//! The keys are an identity provider's own, at the address that the settings name, so they are fetched; access asks through this port, and a host hands it the adapter. The judge of a request waits for the answer, and fetches nothing else. The adapter bounds its own reading, and the judge waits as long as the adapter does.
//!
//! A credential's three instants are judged against the instant that [`Proof::Proved`] carries, and the judge reads no clock of its own: the instant is the one at which the signature was found to be the key's, after whatever reading of the keys the answer waited for. An instant of before that reading would take a credential that ended while it went on, and the reading's own, given for as long as the keys are held, one that ended since; one that the clock has not reached would take a credential whose `nbf` has not come.
//!
//! Each adapter passes [`suite`]. When its keys are read, how long they are kept, that a read which fails empties nothing, which of them count, and that of several of one `kid` each is tried, its own tests hold, since only they say what its source gives, and when. `kinegraph-at-once` runs the suite, or a caller of the port, over an adapter that answers at once, with no runtime.

use std::cmp::Ordering;
use std::future::Future;
use std::time::SystemTime;

use principals::{Algorithm, Proof, Signed};

/// What says whether an identity provider's key signed a credential.
pub trait IdentityProviderKeys {
    /// Returns what the keys of the identity provider of `signed` say of it.
    ///
    /// It is [`Proof::Proved`], with the instant at which that was found, where a key of its `kid`, of the kind that its algorithm takes, signed its bytes; [`Proof::NotProved`] where keys of its `kid` are held and none of them did, one of the other kind among them; [`Proof::NoSuchKey`] where none of its `kid` is; and [`Proof::Unread`] where the keys cannot be read, or the adapter knows no such identity provider. A key that does not count (principals §2.1), such as an RSA key of fewer than 2048 bits, is as if it were not there.
    fn proof(&self, signed: &Signed) -> impl Future<Output = Proof> + Send;
}

/// The prefix of an identity provider that no adapter knows over which [`suite`] is run, written as a prefix is.
const UNKNOWN: &str = "unknown";

/// What an adapter's caller arranged before it runs [`suite`]. The adapter knows the three identity providers of it, and none whose prefix is `unknown`. Its clock stands still, but for the two moves that [`Arranged::read`] and [`suite`] say.
#[derive(Clone, Debug)]
pub struct Arranged {
    /// What a key signed that its identity provider gives, and that no one asked the adapter of before: its bytes and its signature are of one byte or more.
    pub signed: Signed,
    /// The instant at which the adapter's clock stands once the keys of that identity provider are read, and which it reaches only as they are: the source moves it there before it gives them.
    pub read: SystemTime,
    /// What a key of another identity provider signed, whose keys are read as the first one's are, by a `kid` that the first one's keys do not hold, and by the other algorithm than `signed`, so that each of the two is proved once.
    pub other: Signed,
    /// What was signed for an identity provider whose keys cannot be read.
    pub unreadable: Signed,
}

/// What [`suite`] asks an adapter of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// What the key signed, first and once the adapter's clock was moved on.
    Signed,
    /// What the other identity provider's key signed.
    Other,
    /// What the key signed, with another byte at the end of what was signed.
    OtherBytes,
    /// What the key signed, with another byte at the end of the signature.
    OtherSignature,
    /// What the key signed, by the other algorithm, which takes a key of another kind.
    OtherAlgorithm,
    /// What the key signed, by a `kid` that the keys do not hold.
    OtherKid,
    /// What the other identity provider's key signed, by its `kid`, for the first identity provider.
    OtherProvider,
    /// What was signed for an identity provider whose keys cannot be read.
    Unreadable,
    /// What the key signed, for an identity provider that the adapter does not know.
    Unknown,
}

/// How an adapter breaks the port: what [`suite`] returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// It gave another answer than the port's.
    Answered {
        /// What it was asked.
        asked: Asked,
        /// What it answered.
        proof: Proof,
    },
    /// It gave its proof an instant of before the one at which it found it: of before its keys were read, or of before it was asked.
    Early {
        /// The instant that it gave.
        at: SystemTime,
        /// The instant that its clock had reached: as the keys were read, or as it was moved on.
        reached: SystemTime,
    },
    /// It gave its proof an instant that its clock has not reached.
    Late {
        /// The instant that it gave.
        at: SystemTime,
        /// The instant that its clock had reached.
        reached: SystemTime,
    },
}

/// Holds an adapter to the port, in the state that its caller arranged, and returns how it breaks it, if it does: what the key signed is proved, at the instant at which the clock stands as the keys were read, and again at the one at which it stands as it was moved on; the same with other bytes, another signature or the other algorithm is not; by a `kid` that the keys do not hold there is no such key; and of an identity provider whose keys cannot be read, or that the adapter does not know, nothing is known. Each identity provider's keys prove its own credentials alone: what another's key signed, by the other algorithm, is proved of that other, and of the first there is no such key. An adapter that looks a `kid` up among the keys of every one of them is found by it: whoever holds one identity provider's key would write the credentials of each other.
///
/// `later` moves the adapter's clock on while the keys that it read stay held, and returns the instant at which the clock stands from then on. An adapter that gives each proof the instant at which it read the keys is found by it: it would take a credential that ended since, for as long as it holds them.
///
/// # Errors
///
/// Returns the first [`Broken`] that is found.
pub async fn suite(
    adapter: &impl IdentityProviderKeys,
    arranged: &Arranged,
    later: impl FnOnce() -> SystemTime,
) -> Result<(), Broken> {
    let Arranged {
        signed,
        read,
        other,
        unreadable: _,
    } = arranged;
    proves(adapter, Asked::Signed, signed, *read).await?;
    let moved = later();
    proves(adapter, Asked::Signed, signed, moved).await?;
    proves(adapter, Asked::Other, other, moved).await?;
    for (asked, signed, expected) in unproved(arranged) {
        let proof = adapter.proof(&signed).await;
        if proof != expected {
            return Err(Broken::Answered { asked, proof });
        }
    }
    Ok(())
}

/// Returns each question of [`suite`] to which the answer is no proof, with its answer.
fn unproved(arranged: &Arranged) -> impl Iterator<Item = (Asked, Signed, Proof)> {
    let Arranged {
        signed,
        read: _,
        other,
        unreadable,
    } = arranged;
    let rows = [
        (
            Asked::OtherBytes,
            Signed {
                bytes: changed(&signed.bytes),
                ..signed.clone()
            },
            Proof::NotProved,
        ),
        (
            Asked::OtherSignature,
            Signed {
                signature: changed(&signed.signature),
                ..signed.clone()
            },
            Proof::NotProved,
        ),
        (
            Asked::OtherAlgorithm,
            Signed {
                algorithm: match signed.algorithm {
                    Algorithm::Rs256 => Algorithm::Es256,
                    Algorithm::Es256 => Algorithm::Rs256,
                },
                ..signed.clone()
            },
            Proof::NotProved,
        ),
        (
            Asked::OtherKid,
            Signed {
                kid: format!("{} of no key", signed.kid),
                ..signed.clone()
            },
            Proof::NoSuchKey,
        ),
        (
            Asked::OtherProvider,
            Signed {
                prefix: signed.prefix.clone(),
                ..other.clone()
            },
            Proof::NoSuchKey,
        ),
        (Asked::Unreadable, unreadable.clone(), Proof::Unread),
    ];
    let unknown = UNKNOWN.parse().ok().map(|prefix| {
        let signed = Signed {
            prefix,
            ..signed.clone()
        };
        (Asked::Unknown, signed, Proof::Unread)
    });
    rows.into_iter().chain(unknown)
}

/// Holds that an adapter whose clock stands at the instant `reached` proves `signed`, which is what `asked` says, at that instant.
async fn proves(
    adapter: &impl IdentityProviderKeys,
    asked: Asked,
    signed: &Signed,
    reached: SystemTime,
) -> Result<(), Broken> {
    match adapter.proof(signed).await {
        Proof::Proved { at } => match at.cmp(&reached) {
            Ordering::Less => Err(Broken::Early { at, reached }),
            Ordering::Equal => Ok(()),
            Ordering::Greater => Err(Broken::Late { at, reached }),
        },
        proof @ (Proof::NotProved | Proof::NoSuchKey | Proof::Unread) => {
            Err(Broken::Answered { asked, proof })
        }
    }
}

/// Returns `bytes` with its last byte changed in one bit.
fn changed(bytes: &[u8]) -> Vec<u8> {
    let mut changed = bytes.to_vec();
    if let Some(last) = changed.last_mut() {
        *last ^= 1;
    }
    changed
}
