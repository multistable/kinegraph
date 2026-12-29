// SPDX-License-Identifier: Apache-2.0
//! Why a start or a write is not kept, where what it reads was not read: the refusal of a read's.

use kinegraph_kept_runs::{NotKept, NotRead};

/// The refusal of a start or a write, where what it reads was not read, is the read's.
///
/// Scenario: a read's two refusals, each made a start's or a write's.
///
/// Expected behavior:
/// - `Unavailable` is `Unavailable`, and `Unreadable` is `Unreadable`.
#[test]
fn each_refusal_of_a_start_or_a_write_is_what_a_read_refuses() {
    assert_eq!(
        [NotRead::Unavailable, NotRead::Unreadable].map(NotKept::from),
        [NotKept::Unavailable, NotKept::Unreadable]
    );
}
