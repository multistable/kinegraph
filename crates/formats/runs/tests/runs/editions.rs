// SPDX-License-Identifier: Apache-2.0
//! The edition against machine §1 and versions §2: edition `1`, written as a number, and no other.

use kinegraph_runs::Edition;
use serde_json::json;

use crate::literals::read;

/// The edition that this build carries is written as its number, and read back from it.
///
/// Scenario: edition `1` is written, and the number is read.
///
/// Expected behavior:
/// - it is written as the number 1, and read back as itself.
#[test]
fn edition_one_is_written_as_its_number_and_read_back() {
    let written = json!(Edition::One);
    assert_eq!(written, json!(1));
    assert_eq!(read::<Edition>(&written), Some(Edition::One));
}

/// An edition that this build does not carry is refused, and so is one not written as a whole number.
///
/// Scenario: numbers of editions that this build does not carry, and an edition written in other forms, are read.
///
/// Expected behavior:
/// - 0, 2 and a number past any edition are refused;
/// - `1` as text, `1.0`, -1 and null are refused.
#[test]
fn an_edition_that_the_build_does_not_carry_is_refused() {
    for refused in [
        json!(0),
        json!(2),
        json!(u64::MAX),
        json!("1"),
        json!(1.0),
        json!(-1),
        json!(null),
    ] {
        assert_eq!(read::<Edition>(&refused), None, "{refused}");
    }
}
