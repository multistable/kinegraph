// SPDX-License-Identifier: Apache-2.0
//! A key on P-256 that a test makes as it runs and that signs what it asks, and the document that gives its public half. It stands once, here, and the tests of a program that takes signed credentials include it by its path.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair as _};
use serde_json::{Value, json};

/// A key on P-256, which no file holds.
pub(crate) struct Signing {
    /// The key.
    pair: EcdsaKeyPair,
    /// Where its signatures' random numbers come from.
    random: SystemRandom,
}

impl Signing {
    /// Returns a key that is made here.
    pub(crate) fn new() -> Self {
        let random = SystemRandom::new();
        let made = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &random).unwrap();
        let pair =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, made.as_ref(), &random)
                .unwrap();
        Self { pair, random }
    }

    /// Returns the public half, as a set of keys writes it, of the `kid` `kid`.
    pub(crate) fn public(&self, kid: &str) -> Value {
        let point = &self.pair.public_key().as_ref()[1..];
        let [x, y] = [&point[..32], &point[32..]].map(|half| URL_SAFE_NO_PAD.encode(half));
        json!({"kty": "EC", "crv": "P-256", "use": "sig", "kid": kid, "x": x, "y": y})
    }

    /// Returns the key's signature of `bytes`, as `ES256` writes one.
    pub(crate) fn sign(&self, bytes: &[u8]) -> Vec<u8> {
        self.pair
            .sign(&self.random, bytes)
            .unwrap()
            .as_ref()
            .to_vec()
    }
}
