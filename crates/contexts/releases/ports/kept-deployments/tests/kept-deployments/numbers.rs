// SPDX-License-Identifier: Apache-2.0
//! A deployment's number read from the whole number that a store keeps, at the edges of its range.

use std::num::NonZeroU32;

use kinegraph_kept_deployments::{NotRead, counted};

/// A deployment's number is read as itself from 1 to the last that it can be, and a whole number outside that range cannot be read back.
///
/// Scenario: 1, 2³² − 1, 0, −1, 2³² and 2³² + 1, which 32 bits would hold as 1, are each read as a store's.
///
/// Expected behavior:
/// - 1 and 2³² − 1 are themselves;
/// - each other is `Unreadable`.
#[test]
fn a_kept_number_is_read_from_1_to_the_last_of_32_bits() {
    let last = i64::from(u32::MAX);

    let read =
        [1, last, 0, -1, last + 1, last + 2].map(|number| counted(number).map(NonZeroU32::get));

    assert_eq!(
        read,
        [
            Ok(1),
            Ok(u32::MAX),
            Err(NotRead::Unreadable),
            Err(NotRead::Unreadable),
            Err(NotRead::Unreadable),
            Err(NotRead::Unreadable)
        ]
    );
}
