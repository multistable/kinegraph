// SPDX-License-Identifier: Apache-2.0
//! Whether an identity provider's key signed a credential: what access asks of whoever reads the identity providers' keys (principals §2.1, checks 4 and 5).
//!
//! The keys are an identity provider's own, at the address that the settings name, so they are fetched; access asks through this port, and a host hands it the adapter. The judge of a request waits for the answer, and for nothing else of the network.
//!
//! A credential's three instants are judged against the instant that [`Proof::Proved`] carries, and the judge reads no clock of its own: the instant is the one at which the signature was found to be the key's, after whatever reading of the keys the answer waited for. An instant of before that reading would take a credential that ended while it went on, and the reading's own, given for as long as the keys are held, one that ended since.
//!
//! Each adapter passes [`suite`]. When its keys are read, how long they are kept, and that a read which fails empties nothing, its own tests hold, since only it can move its clock and stop its source. `kinegraph-at-once` runs the suite, or a caller of the port, over an adapter that answers at once, with no runtime.

use std::future::Future;
use std::time::SystemTime;

use principals::{Algorithm, Proof, Signed};

/// What says whether an identity provider's key signed a credential.
pub trait IdentityProviderKeys {
    /// Returns what the keys of the identity provider of `signed` say of it.
    ///
    /// It is [`Proof::Proved`], with the instant at which that was found, where a key of its `kid`, of the kind that its algorithm takes, signed its bytes; [`Proof::NotProved`] where keys of its `kid` are held and none of them did, one of the other kind among them; [`Proof::NoSuchKey`] where none of its `kid` is; and [`Proof::Unread`] where the keys cannot be read, or the adapter knows no such identity provider.
    fn proof(&self, signed: &Signed) -> impl Future<Output = Proof> + Send;
}

/// What an adapter's caller arranged before it runs [`suite`].
#[derive(Clone, Debug)]
pub struct Arranged {
    /// What a key signed that its identity provider gives, and that no one asked the adapter of before: its bytes and its signature are of one byte or more.
    pub signed: Signed,
    /// An instant that the adapter's clock reaches only as the keys of that identity provider are read, such as one to which the source moves it before it gives them.
    pub read: SystemTime,
    /// The same of an identity provider whose keys cannot be read.
    pub unreadable: Signed,
}

/// What [`suite`] asks an adapter of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// What the key signed, first and once the adapter's clock was moved on.
    Signed,
    /// The same with another byte at the end of what was signed.
    OtherBytes,
    /// The same with another byte at the end of the signature.
    OtherSignature,
    /// The same by the other algorithm, which takes a key of another kind.
    OtherAlgorithm,
    /// The same by a `kid` that the keys do not hold.
    OtherKid,
    /// What was signed for an identity provider whose keys cannot be read.
    Unreadable,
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
}

/// Holds an adapter to the port, in the state that its caller arranged, and returns how it breaks it, if it does: what the key signed is proved, at an instant no earlier than the keys' reading, and again at one no earlier than that of the second question; the same with other bytes, another signature or the other algorithm is not; by a `kid` that the keys do not hold there is no such key; and of an identity provider whose keys cannot be read nothing is known.
///
/// `later` moves the adapter's clock on while the keys that it read stay held, and returns the instant at which the clock then stands. An adapter that gives each proof the instant at which it read the keys is found by it: it would take a credential that ended since, for as long as it holds them.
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
        unreadable,
    } = arranged;
    proves(adapter, Asked::Signed, signed, *read).await?;
    proves(adapter, Asked::Signed, signed, later()).await?;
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
        (Asked::Unreadable, unreadable.clone(), Proof::Unread),
    ];
    for (asked, signed, expected) in rows {
        let proof = adapter.proof(&signed).await;
        if proof != expected {
            return Err(Broken::Answered { asked, proof });
        }
    }
    Ok(())
}

/// Holds that an adapter whose clock has reached the instant `reached` proves `signed`, which is what `asked` says, at no earlier an instant.
async fn proves(
    adapter: &impl IdentityProviderKeys,
    asked: Asked,
    signed: &Signed,
    reached: SystemTime,
) -> Result<(), Broken> {
    match adapter.proof(signed).await {
        Proof::Proved { at } if at < reached => Err(Broken::Early { at, reached }),
        Proof::Proved { at: _ } => Ok(()),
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
