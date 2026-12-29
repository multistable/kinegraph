// SPDX-License-Identifier: Apache-2.0
//! A number of a record as a store keeps a whole number, and back, at the edges of each.

use std::num::NonZeroU64;

use kinegraph_kept_runs::{NotRead, counted, whole};

/// The last whole number that a store keeps.
const LAST: u64 = i64::MAX.unsigned_abs();

/// A number is kept as itself up to the last whole number that a store keeps, and one past it is not served.
///
/// Scenario: 1, 2⁶³ − 1, 2⁶³ and the last number that a record could be given are each made what a store keeps.
///
/// Expected behavior:
/// - 1 and 2⁶³ − 1 are themselves;
/// - 2⁶³ and the last are `Unavailable`.
#[test]
fn a_number_is_kept_up_to_the_last_that_a_store_keeps() {
    let kept = [1, LAST, LAST + 1, u64::MAX].map(|number| whole(NonZeroU64::new(number).unwrap()));

    assert_eq!(
        kept,
        [
            Ok(1),
            Ok(i64::MAX),
            Err(NotRead::Unavailable),
            Err(NotRead::Unavailable)
        ]
    );
}

/// A whole number that a store keeps is read as itself from 1, and one below 1 cannot be read back.
///
/// Scenario: 1, 2⁶³ − 1, 0, −1 and −2⁶³ are each read as a store's.
///
/// Expected behavior:
/// - 1 and 2⁶³ − 1 are themselves;
/// - 0, −1 and −2⁶³ are `Unreadable`.
#[test]
fn a_kept_number_is_read_from_1() {
    let read = [1, i64::MAX, 0, -1, i64::MIN].map(|number| counted(number).map(NonZeroU64::get));

    assert_eq!(
        read,
        [
            Ok(1),
            Ok(LAST),
            Err(NotRead::Unreadable),
            Err(NotRead::Unreadable),
            Err(NotRead::Unreadable)
        ]
    );
}
