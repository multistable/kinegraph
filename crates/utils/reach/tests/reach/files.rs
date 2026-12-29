// SPDX-License-Identifier: Apache-2.0
//! What the path of a file that a program is told names (settings §4.8).

use std::cell::Cell;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};

use kinegraph_reach::{Probed, probed, resolved};

/// Returns this crate's folder, which holds `Cargo.toml` and the folder `src`.
fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Returns why `path` cannot be read as a file, as [`probed`] says it, asked with no folder to read a relative path from.
fn unreadable(path: &Path) -> Option<String> {
    match probed(path, &|| None) {
        Probed::Unreadable(why) => Some(why),
        Probed::Readable(_) | Probed::Missing(_) | Probed::NoFolder => None,
    }
}

/// A path names a file that can be read, nothing, or what is no file, and the words that say why never repeat it.
///
/// Scenario: the crate's own `Cargo.toml` is asked; a file that is not there; the crate's folder; the null device, which is no regular file; a path under `Cargo.toml`, as though it were a folder; and paths that end in `/`, `/.` and `/..`, where nothing is.
///
/// Expected behavior:
/// - the first is readable and the second missing, each by its path;
/// - the others are unreadable: a folder; not a file; what the system says, which holds no path; and a folder's name, not a file's, three times.
#[test]
fn a_path_names_a_file_that_is_read_nothing_or_what_is_no_file() {
    let (file, missing) = (here().join("Cargo.toml"), here().join("missing.toml"));
    let under = file.join("under");
    let said = std::fs::File::open(&under).unwrap_err().to_string();

    assert_eq!(probed(&file, &|| None), Probed::Readable(file.clone()));
    assert_eq!(probed(&missing, &|| None), Probed::Missing(missing));
    assert_eq!(unreadable(&here()).as_deref(), Some("it is a folder"));
    assert_eq!(
        unreadable(Path::new("/dev/null")).as_deref(),
        Some("it is not a file")
    );
    assert_eq!(unreadable(&under), Some(format!("it is not read: {said}")));
    for ending in ["missing/", "missing/.", "missing/.."] {
        assert_eq!(
            unreadable(&here().join(ending)).as_deref(),
            Some("it names a folder, not a file"),
            "{ending}"
        );
    }
}

/// What a path is is asked before anything is opened, so that nothing is opened that is no regular file.
///
/// Scenario: a path names a Unix socket, which the system refuses to open.
///
/// Expected behavior:
/// - the path is unreadable as what is not a file, and not by what the system says of opening it.
#[test]
fn a_socket_is_not_a_file_whatever_the_system_says_of_opening_it() {
    // The system bounds a socket's path near 100 bytes, which the build's folder, as deep as the checkout, may pass.
    let socket = std::env::temp_dir().join(format!("kinegraph-reach-{}", std::process::id()));
    let _listener = UnixListener::bind(&socket).unwrap();

    let why = unreadable(&socket);
    std::fs::remove_file(&socket).unwrap();

    assert_eq!(why.as_deref(), Some("it is not a file"));
}

/// A relative path is read from the folder that the program was started in, which is asked for only then.
///
/// Scenario: an absolute path and `Cargo.toml` are asked with the crate's folder, which counts how often it is asked for; then `Cargo.toml` where the folder is gone.
///
/// Expected behavior:
/// - the absolute path is itself, and the folder was not asked for;
/// - the relative one is the crate's `Cargo.toml`, readable, and the folder was asked for once;
/// - where the folder is gone, the relative one resolves to nothing, and there is no folder to read it from.
#[test]
fn a_relative_path_is_read_from_the_folder_which_is_asked_for_only_then() {
    let asked = Cell::new(0);
    let started = || {
        asked.set(asked.get() + 1);
        Some(here())
    };
    let (absolute, relative) = (here().join("missing.toml"), Path::new("Cargo.toml"));

    assert_eq!(resolved(&absolute, &started), Some(absolute));
    assert_eq!(asked.get(), 0);
    let read = probed(relative, &started);
    assert_eq!(read, Probed::Readable(here().join("Cargo.toml")));
    assert_eq!(asked.get(), 1);
    assert_eq!(resolved(relative, &|| None), None);
    assert_eq!(probed(relative, &|| None), Probed::NoFolder);
}
