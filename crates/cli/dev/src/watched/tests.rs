// SPDX-License-Identifier: Apache-2.0
//! The tests of the system's watcher as `dev` makes it: the words that it is asked for, and what it watches. They read its own words, which the crate gives to no caller.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use super::{Word, watcher};

/// How long a test waits for the word that names the file that it puts in the folder.
const PATIENCE: Duration = Duration::from_secs(30);

/// Returns a folder of the test `name`'s own, empty, under the workspace's `target/tmp`, as the system resolves it.
fn folder(name: &str) -> PathBuf {
    let folder = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "..",
        "target",
        "tmp",
        &format!("kinegraph-cli-dev-{name}"),
    ]
    .iter()
    .collect::<PathBuf>();
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    fs::canonicalize(&folder).unwrap()
}

/// Returns the words that `words` gives before the first that names a file of the name `new`, which comes within [`PATIENCE`].
fn before(words: &Receiver<Word>, new: &str) -> Vec<notify::Event> {
    let mut before = Vec::new();
    loop {
        let event = words.recv_timeout(PATIENCE).unwrap().unwrap();
        let names_new =
            (event.paths.iter()).any(|path| path.file_name().is_some_and(|name| name == new));
        if names_new {
            return before;
        }
        before.push(event);
    }
}

/// The watcher is asked for the words that tell of a change alone: `dev`'s own look at the folder, which lists it and reads its files, gives it no word.
///
/// This bites under inotify, where the library's default asks for each open, a folder's among them; `FSEvents` tells of no open, so on macOS the test passes either way.
///
/// Scenario: a folder holds `kept.txt`; once the watcher is made over it, the folder is listed and `kept.txt` is read, as `dev`'s look does; then `new.txt` is written in the folder.
///
/// Expected behavior:
/// - the folder held one entry, and `kept.txt` its four bytes;
/// - no word before the one that names `new.txt` is of an access.
#[test]
fn dev_s_own_look_at_the_folder_gives_the_watcher_no_word() {
    let folder = folder("watched-look");
    fs::write(folder.join("kept.txt"), "kept").unwrap();
    let (word, words) = channel();
    let _watcher = watcher(&folder, word).unwrap();

    let listed = fs::read_dir(&folder).unwrap().count();
    let read = fs::read(folder.join("kept.txt")).unwrap();
    fs::write(folder.join("new.txt"), "new").unwrap();
    let before = before(&words, "new.txt");

    let accesses = (before.iter())
        .filter(|event| event.kind.is_access())
        .count();
    assert_eq!((listed, read.len(), accesses), (1, 4, 0), "{before:?}");
}

/// The watcher follows no link: what a link in the folder names, outside it, gives it no word, as `dev` answers none of what a link names (project §5).
///
/// This bites under inotify, where the library's default follows a link into the folder that it names; `FSEvents` watches the folder's own tree, so on macOS the test passes either way.
///
/// Scenario: a folder holds `outside`, a link to a folder beside it; once the watcher is made over it, `inner.txt` is written in the folder that the link names; then `new.txt` is written in the watched folder.
///
/// Expected behavior:
/// - no word before the one that names `new.txt` names a path under `outside`: a word of the link itself may come, since `dev` answers a change of the link.
#[test]
fn what_a_link_names_gives_the_watcher_no_word() {
    let session = folder("watched-link");
    let (watched, elsewhere) = (session.join("watched"), session.join("elsewhere"));
    fs::create_dir(&watched).unwrap();
    fs::create_dir(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, watched.join("outside")).unwrap();
    let (word, words) = channel();
    let _watcher = watcher(&watched, word).unwrap();

    fs::write(elsewhere.join("inner.txt"), "inner").unwrap();
    fs::write(watched.join("new.txt"), "new").unwrap();
    let before = before(&words, "new.txt");

    let under = watched.join("outside");
    let through = (before.iter())
        .filter(|event| (event.paths.iter()).any(|path| path.starts_with(&under) && *path != under))
        .count();
    assert_eq!(through, 0, "{before:?}");
}
