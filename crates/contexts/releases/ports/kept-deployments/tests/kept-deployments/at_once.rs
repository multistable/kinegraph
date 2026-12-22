// SPDX-License-Identifier: Apache-2.0
//! A future is run at once: its output where it is ready when it is first asked, and none where it is not.

use std::future::{pending, poll_fn, ready};
use std::mem;
use std::task::Poll;

use kinegraph_kept_deployments::at_once;

/// A future that is ready when it is first asked gives its output, and one that is pending gives none.
///
/// Scenario: a future that is ready with `7`, and one that is always pending, are each run at once.
///
/// Expected behavior:
/// - the first gives `7`;
/// - the second gives none.
#[test]
fn a_future_gives_its_output_at_once_or_none() {
    assert_eq!(at_once(ready(7)), Some(7));
    assert_eq!(at_once(pending::<u8>()), None);
}

/// A future that is ready only when it is asked a second time gives none: it is asked once.
///
/// Scenario: a future that is pending when it is first asked, and ready with `7` after, is run at once.
///
/// Expected behavior:
/// - it gives none.
#[test]
fn a_future_ready_only_when_asked_again_gives_none() {
    let mut asked = false;
    let later = poll_fn(|_| {
        if mem::replace(&mut asked, true) {
            Poll::Ready(7)
        } else {
            Poll::Pending
        }
    });

    assert_eq!(at_once(later), None);
}
