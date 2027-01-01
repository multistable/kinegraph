// SPDX-License-Identifier: Apache-2.0
//! A compact JSON Web Signature, put together from what its three parts hold, and the instant at which the tests' server judges one. It stands once, here, and the tests of `api/requests` and of the program include it by its path.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// The server's clock in the tests, in seconds from the first of 1970.
pub(crate) const NOW: u32 = 1_800_000_000;

/// Returns the instant [`NOW`].
pub(crate) fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW.into())
}

/// Returns what a key signs of a compact JSON Web Signature whose header and claims are the texts `header` and `claims`: its first two parts.
pub(crate) fn to_sign(header: &str, claims: &str) -> String {
    [header, claims]
        .map(|part| URL_SAFE_NO_PAD.encode(part))
        .join(".")
}

/// Returns a compact JSON Web Signature whose header and claims are the texts `header` and `claims`, and whose signature is the bytes of `signature`.
pub(crate) fn compact(header: &str, claims: &str, signature: impl AsRef<[u8]>) -> String {
    let signature = URL_SAFE_NO_PAD.encode(signature);
    format!("{}.{signature}", to_sign(header, claims))
}
