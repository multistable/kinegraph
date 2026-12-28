// SPDX-License-Identifier: Apache-2.0
//! The watcher's word for its errors, and what a start that cannot watch says, asked through the crate's exports.

use std::io;

use kinegraph_cli_dev::{kind, unwatched};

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

/// The limit on what one user watches has a word of its own, `watch_limit_reached`, which the watcher gives at a start and later as a word's error alike.
///
/// Scenario: the kind of the watcher's error that the system's limit on watches is reached is asked.
///
/// Expected behavior:
/// - `watch_limit_reached`.
#[test]
fn the_limit_on_watches_is_said_by_a_word_of_its_own() {
    let reached = notify::Error::new(notify::ErrorKind::MaxFilesWatch);

    assert_eq!(kind(&reached), "watch_limit_reached");
}

/// A start that cannot watch the project's folder says why by the kind alone, and, where the system's limit on watched folders is reached, what an author can do.
///
/// Scenario: what a start says is asked of the watcher's error that the limit is reached, and of one that the system refused.
///
/// Expected behavior:
/// - of the limit: its word, that the limit is reached, and that it is raised, on Linux by `fs.inotify.max_user_watches`;
/// - of the refusal: its kind alone.
#[test]
fn a_start_past_the_limit_on_watches_says_what_an_author_can_do() {
    let reached = notify::Error::new(notify::ErrorKind::MaxFilesWatch);
    let refused = notify::Error::io(io::Error::from(io::ErrorKind::PermissionDenied));

    let said = [unwatched(&reached), unwatched(&refused)];

    assert_eq!(
        said,
        [
            "cannot watch the project's folder: watch_limit_reached: the system's limit on watched folders is reached: raise it (on Linux, fs.inotify.max_user_watches)",
            "cannot watch the project's folder: permission_denied",
        ]
    );
}
