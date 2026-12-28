// SPDX-License-Identifier: Apache-2.0
//! The watcher's word for its errors, asked through the crate's exports.

use std::io;

use kinegraph_cli_dev::kind;

/// The watcher's error is said by the kind of the system's error that it holds, a folder that is not there as `not_found`, and any other as `other`, never by its words.
///
/// Scenario: the kind of an error of the system refused, of a folder that is not there, and of the watcher's own words, is asked.
///
/// Expected behavior:
/// - `permission_denied`, `not_found` and `other`.
#[test]
fn a_watcher_s_error_is_said_by_its_kind() {
    let refused = notify::Error::io(io::Error::from(io::ErrorKind::PermissionDenied));
    let not_there = notify::Error::path_not_found();
    let its_own = notify::Error::generic("the watcher's own words");

    let kinds = [kind(&refused), kind(&not_there), kind(&its_own)];

    assert_eq!(kinds, ["permission_denied", "not_found", "other"]);
}
