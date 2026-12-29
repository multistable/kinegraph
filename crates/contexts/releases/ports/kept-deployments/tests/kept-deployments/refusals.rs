// SPDX-License-Identifier: Apache-2.0
//! Why a deployment is not kept, where what its keep reads was not read: the refusal of a read's.

use kinegraph_kept_deployments::{NotKept, NotRead};

/// The refusal of a keep, where what it reads was not read, is the read's.
///
/// Scenario: a read's two refusals, each made a keep's.
///
/// Expected behavior:
/// - `Unavailable` is `Unavailable`, and `Unreadable` is `Unreadable`.
#[test]
fn each_refusal_of_a_keep_is_what_a_read_refuses() {
    assert_eq!(
        [NotRead::Unavailable, NotRead::Unreadable].map(NotKept::from),
        [NotKept::Unavailable, NotKept::Unreadable]
    );
}
