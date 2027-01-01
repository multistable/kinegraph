// SPDX-License-Identifier: Apache-2.0
//! A compact JSON Web Signature, put together from what its three parts hold, and the instant at which the tests' server judges one. It stands once, here, and the tests of `api/requests` include it by its path.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// The server's clock in the tests, in seconds from the first of 1970.
pub(crate) const NOW: u32 = 1_800_000_000;

/// Returns the instant [`NOW`].
pub(crate) fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW.into())
}

/// Returns a compact JSON Web Signature whose header, claims and signature are the bytes of the texts `header`, `claims` and `signature`.
pub(crate) fn compact(header: &str, claims: &str, signature: &str) -> String {
    [header, claims, signature]
        .map(|part| URL_SAFE_NO_PAD.encode(part))
        .join(".")
}
