// SPDX-License-Identifier: Apache-2.0
//! The digest of a value: the SHA-256 of its canonical form (document §1, deployments §1). The
//! check makes every digest: a graph's, of its document as written; a manifest's, of it as
//! written; and a revision's, of the value that deployments §1 states, for whoever asks. Held by
//! a reader.

use graphs::Digest;
use serde_json::Value;
use sha2::{Digest as _, Sha256};

/// Returns the digest of `value`: the SHA-256 of its canonical form, as RFC 8785 writes it, in
/// the form that deployments §1 writes. Two values that differ only in the order of an object's
/// keys, or in how a text or a number is written, have one digest; a list's order is in it.
///
/// A caller bounds how deep `value` nests before it asks, as the canonical form's writer asks
/// of its own callers: a document and a manifest that the check took nest at most 256 levels.
///
/// # Panics
///
/// Never: only a number that no finite double holds has no canonical form, and only
/// `serde_json`'s feature `arbitrary_precision`, which no build of kinegraph switches on,
/// makes a value that holds one.
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "a value holds no number that no finite double holds, since no build switches on \
              serde_json's arbitrary_precision"
)]
pub fn digest(value: &Value) -> Digest {
    let form =
        canonical::canonical(value).expect("a value holds no number that no finite double holds");
    Digest::from_sha256(Sha256::digest(form).into())
}
