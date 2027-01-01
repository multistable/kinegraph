// SPDX-License-Identifier: Apache-2.0
//! Why a write is not kept, where what it reads was not read: each write's refusal of a read's.

use kinegraph_kept_live_runs::{
    NotBeaten, NotFired, NotHandedOut, NotRead, NotRecorded, NotSettled, NotStepped,
};

/// Each write's refusal, where what the write reads was not read, is the read's: a read that the store did not serve, and one that cannot be read back.
///
/// Scenario: a read's two refusals, each made a step's, a settlement's, a timer's firing's, a message's, a hand-out's and a beat's.
///
/// Expected behavior:
/// - `Unavailable` is each write's `Unavailable`, and `Unreadable` each write's `Unreadable`.
#[test]
fn each_refusal_of_a_write_is_what_a_read_refuses() {
    use NotRead::{Unavailable, Unreadable};
    let rows = [
        (
            Unavailable,
            NotStepped::Unavailable,
            NotSettled::Unavailable,
            NotRecorded::Unavailable,
        ),
        (
            Unreadable,
            NotStepped::Unreadable,
            NotSettled::Unreadable,
            NotRecorded::Unreadable,
        ),
    ];
    for (not_read, stepped, settled, recorded) in rows {
        assert_eq!(NotStepped::from(not_read), stepped, "{not_read:?}");
        assert_eq!(NotSettled::from(not_read), settled, "{not_read:?}");
        assert_eq!(NotRecorded::from(not_read), recorded, "{not_read:?}");
    }
    let rows = [
        (
            Unavailable,
            NotFired::Unavailable,
            NotHandedOut::Unavailable,
            NotBeaten::Unavailable,
        ),
        (
            Unreadable,
            NotFired::Unreadable,
            NotHandedOut::Unreadable,
            NotBeaten::Unreadable,
        ),
    ];
    for (not_read, fired, handed_out, beaten) in rows {
        assert_eq!(NotFired::from(not_read), fired, "{not_read:?}");
        assert_eq!(NotHandedOut::from(not_read), handed_out, "{not_read:?}");
        assert_eq!(NotBeaten::from(not_read), beaten, "{not_read:?}");
    }
}
