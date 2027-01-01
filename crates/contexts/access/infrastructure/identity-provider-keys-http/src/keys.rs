// SPDX-License-Identifier: Apache-2.0
//! An identity provider's keys, as the document at its address gives them, and what they say of a signature (principals §2.1, checks 4 and 5; RFC 7517, RFC 7518 §6).
//!
//! The verification is ring's whole: this names the key and its algorithm, and compares nothing. A key on P-256 is handed to it as the point that its two coordinates are, and an RSA key as its two numbers.

use std::ops::RangeInclusive;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use principals::{Algorithm, Signed};
use ring::signature::{
    ECDSA_P256_SHA256_FIXED, RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents, UnparsedPublicKey,
};
use serde_json::Value;

/// The bits of an RSA key that counts, from the least to the most.
const RSA_BITS: RangeInclusive<usize> = 2_048..=8_192;

/// The bytes of each coordinate of a point on P-256 (RFC 7518 §6.2.1.2).
const COORDINATE_BYTES: usize = 32;

/// The byte before the two coordinates of a point that is written whole (SEC 1 §2.3.3).
const WHOLE_POINT: u8 = 4;

/// The keys of an identity provider that count, in their document's order.
#[derive(Debug)]
pub(crate) struct Keys(Vec<Key>);

/// A key that counts.
#[derive(Debug)]
struct Key {
    /// Its name among its identity provider's.
    kid: String,
    /// What it verifies with.
    kind: Kind,
}

/// What a key verifies with, by its kind.
#[derive(Debug)]
enum Kind {
    /// An RSA key.
    Rsa {
        /// Its modulus, the first byte no zero.
        modulus: Vec<u8>,
        /// Its exponent, the first byte no zero.
        exponent: Vec<u8>,
    },
    /// A key on the curve P-256: its point, written whole.
    P256(Vec<u8>),
}

/// What keys say of a signature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    /// A key of its `kid` signed the bytes.
    Proved,
    /// None of the keys of its `kid` did.
    NotProved,
    /// None is of its `kid`.
    NoSuchKey,
}

impl Keys {
    /// Returns the keys that count among those of `document`, or none where it is no set of keys: a JSON object whose `keys` is a list (RFC 7517 §5).
    ///
    /// A key counts that names a `kid`, whose `use` is `sig` or is not there, and that is an RSA key of 2048 to 8192 bits or a key on the curve P-256. Any other is passed over, as is an item that is no key.
    pub(crate) fn read(document: &[u8]) -> Option<Self> {
        let document: Value = serde_json::from_slice(document).ok()?;
        let keys = document.get("keys")?.as_array()?;
        Some(Self(keys.iter().filter_map(Key::read).collect()))
    }

    /// Returns whether one of the keys is of `kid`.
    pub(crate) fn hold(&self, kid: &str) -> bool {
        self.0.iter().any(|key| key.kid == kid)
    }

    /// Returns what the keys say of `signed`.
    pub(crate) fn say(&self, signed: &Signed) -> Said {
        if !self.hold(&signed.kid) {
            return Said::NoSuchKey;
        }
        let mut of_kid = self.0.iter().filter(|key| key.kid == signed.kid);
        if of_kid.any(|key| key.kind.signed(signed)) {
            Said::Proved
        } else {
            Said::NotProved
        }
    }
}

impl Key {
    /// Returns the key that an item of a set of keys writes, or none where it does not count.
    fn read(item: &Value) -> Option<Self> {
        let for_signing = item.get("use").is_none_or(|of| of.as_str() == Some("sig"));
        if !for_signing {
            return None;
        }
        Some(Self {
            kid: text(item, "kid")?.to_owned(),
            kind: match text(item, "kty")? {
                "RSA" => Kind::rsa(item),
                "EC" => Kind::p256(item),
                _ => None,
            }?,
        })
    }
}

impl Kind {
    /// Returns the RSA key that `item` writes, or none where it writes none of 2048 to 8192 bits.
    fn rsa(item: &Value) -> Option<Self> {
        let [modulus, exponent] = ["n", "e"].map(|name| {
            let number = bytes(item, name)?;
            let zeros = number.iter().take_while(|byte| **byte == 0).count();
            number.get(zeros..).map(<[u8]>::to_vec)
        });
        let (modulus, exponent) = (modulus?, exponent?);
        let first = usize::try_from(modulus.first()?.leading_zeros()).ok()?;
        let bits = modulus.len().saturating_mul(8).saturating_sub(first);
        RSA_BITS
            .contains(&bits)
            .then_some(Self::Rsa { modulus, exponent })
    }

    /// Returns the key on the curve P-256 that `item` writes, or none where it writes none.
    fn p256(item: &Value) -> Option<Self> {
        let (x, y) = (bytes(item, "x")?, bytes(item, "y")?);
        let whole = text(item, "crv")? == "P-256"
            && x.len() == COORDINATE_BYTES
            && y.len() == COORDINATE_BYTES;
        whole.then(|| Self::P256([&[WHOLE_POINT], x.as_slice(), y.as_slice()].concat()))
    }

    /// Returns whether the key signed the bytes of `signed`, by its algorithm: a key of the other kind signed nothing by it.
    fn signed(&self, signed: &Signed) -> bool {
        let Signed {
            prefix: _,
            kid: _,
            algorithm,
            bytes,
            signature,
        } = signed;
        match (self, algorithm) {
            (Self::Rsa { modulus, exponent }, Algorithm::Rs256) => RsaPublicKeyComponents {
                n: modulus,
                e: exponent,
            }
            .verify(&RSA_PKCS1_2048_8192_SHA256, bytes, signature)
            .is_ok(),
            (Self::P256(point), Algorithm::Es256) => {
                UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point)
                    .verify(bytes, signature)
                    .is_ok()
            }
            (
                Self::Rsa {
                    modulus: _,
                    exponent: _,
                },
                Algorithm::Es256,
            )
            | (Self::P256(_), Algorithm::Rs256) => false,
        }
    }
}

/// Returns the text that `item` holds at `name`, or none where it holds none.
fn text<'i>(item: &'i Value, name: &str) -> Option<&'i str> {
    item.get(name)?.as_str()
}

/// Returns the bytes that `item` writes in base64url at `name`, or none where it writes none.
fn bytes(item: &Value, name: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(text(item, name)?).ok()
}
