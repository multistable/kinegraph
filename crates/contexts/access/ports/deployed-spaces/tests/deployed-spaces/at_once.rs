// SPDX-License-Identifier: Apache-2.0
//! A future is run at once: its output where it is ready when it is first asked, and none where it is not.

use std::future::{pending, ready};

use kinegraph_deployed_spaces::at_once;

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
