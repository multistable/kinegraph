// SPDX-License-Identifier: Apache-2.0
//! The time limit of a test that waits on a development server, and what the test says where the limit passes: the last step of the rig that it began. The rig says each of its steps as it begins it, by [`begins`], and a test hands its body to [`within`]. How its server stands, the server's process says for itself as it is dropped (`process.rs`, beside it).

use std::cell::Cell;
use std::future::Future;
use std::pin::pin;
use std::time::Duration;

thread_local! {
    /// The last step of the rig that the test of this thread began: a test's body is polled on the thread of its test alone.
    static BEGUN: Cell<&'static str> = const { Cell::new(NONE) };
}

/// What a test that began no step of the rig says.
const NONE: &str = "none";

/// Keeps `step` as the last step of the rig that this thread's test began, as a failure names it.
pub(crate) fn begins(step: &'static str) {
    BEGUN.set(step);
}

/// Returns what `body`, the work of `of`, gives, and fails where it has not ended within `limit`, saying the last step of the rig that it began. What `body` holds is dropped as the failure unwinds, so its server says how it stands.
pub(crate) async fn within<T>(limit: Duration, of: &str, body: impl Future<Output = T>) -> T {
    BEGUN.set(NONE);
    let mut body = pin!(body);
    let ended = tokio::time::timeout(limit, body.as_mut()).await;
    ended.unwrap_or_else(|_| {
        panic!(
            "{of} did not end within {limit:?}; the last step of the rig that it began: {}",
            BEGUN.get()
        )
    })
}
