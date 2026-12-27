// SPDX-License-Identifier: Apache-2.0
//! What the tests' logger keeps: the library's own lines, and no record of another crate, which a package that the workspace links may say at any level.

use super::lines;

/// A record of another crate's target is not kept, whatever its level.
///
/// Scenario: once the tests' logger is installed, a record of the target `elsewhere::poller` is said through the facade at `trace`.
///
/// Expected behavior:
/// - the lines kept on the test's thread do not hold it.
#[test]
fn a_record_of_another_crate_is_not_kept() {
    let before = lines();

    log::trace!(target: "elsewhere::poller", "registering an event source");

    assert_eq!(lines(), before);
}
