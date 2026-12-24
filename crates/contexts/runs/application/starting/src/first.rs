// SPDX-License-Identifier: Apache-2.0
//! [`first`]: a wait that ends as soon as one of two ends.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;

/// Waits until `one` or `other` ends, whichever is first, and drops both: each is polled in turn, `one` first, at each wake.
pub(crate) async fn first(one: impl Future<Output = ()>, other: impl Future<Output = ()>) {
    let (mut one, mut other) = (pin!(one), pin!(other));
    poll_fn(|context| {
        if one.as_mut().poll(context).is_ready() || other.as_mut().poll(context).is_ready() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
}
