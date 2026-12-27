// SPDX-License-Identifier: Apache-2.0
//! A file that the caller names: its path, read from the folder that the program was started in where it is relative; its text, or why it gives none; a stream read within a bound; and the one folder that a leaf takes.

use std::cell::Cell;
use std::fs::Permissions;
use std::io::{self, Read};
use std::num::NonZeroU32;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use kinegraph_cli_runtime::{
    NotText, file_text, file_text_within, file_toml, one_folder, read_within, resolved,
};
use output::{FileUnreadable, InvalidArgument, NoFile, ProgramRefusal};

/// Returns the folder of these tests' files, made where it is not there.
fn folder() -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("runtime-given");
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The count of the files that these tests wrote in this process, which makes each one's name its own.
static WRITTEN: AtomicU32 = AtomicU32::new(0);

/// Returns the path of a file of its own in the tests' folder, whose name is the process's id, a count and `name`, and which holds `bytes`: one that an earlier run left there, at whatever mode, is removed first.
fn written(name: &str, bytes: &[u8]) -> PathBuf {
    let count = WRITTEN.fetch_add(1, Ordering::Relaxed);
    let path = folder().join(format!("{}-{count}-{name}", std::process::id()));
    if path.exists() {
        std::fs::remove_file(&path).unwrap();
    }
    std::fs::write(&path, bytes).unwrap();
    path
}

/// Returns a path as a refusal holds it.
fn at(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A stream that gives four bytes, and then fails.
struct Failing {
    /// Whether it gave its four bytes.
    gave: bool,
}

impl Read for Failing {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.gave {
            return Err(io::Error::other("the disk is gone"));
        }
        self.gave = true;
        buffer[..4].copy_from_slice(b"four");
        Ok(4)
    }
}

/// A path is itself where it is absolute, and is read from the folder that the program was started in where it is relative, which is asked for then alone.
///
/// Scenario: `resolved` is given an absolute path and a relative one, with a folder that counts how often it is asked; then the relative one, with a folder that is gone.
///
/// Expected behavior:
/// - the absolute path is itself, and the folder is not asked;
/// - the relative path is joined to the folder, which is asked once;
/// - the relative path, where the folder is gone, is none.
#[test]
fn a_path_is_read_from_the_folder_only_where_it_is_relative() {
    let asked = Cell::new(0);
    let started = || {
        asked.set(asked.get() + 1);
        Some(PathBuf::from("/started"))
    };

    let absolute = resolved(Path::new("/elsewhere/settings.toml"), &started);
    assert_eq!(absolute, Some(PathBuf::from("/elsewhere/settings.toml")));
    assert_eq!(asked.get(), 0);
    let relative = resolved(Path::new("settings.toml"), &started);
    assert_eq!(relative, Some(PathBuf::from("/started/settings.toml")));
    assert_eq!(asked.get(), 1);
    assert_eq!(resolved(Path::new("settings.toml"), &|| None), None);
}

/// A file's text is read whole, and a file that gives none is said by why, with its path as a line carries it; the reader within a bound says the same of each.
///
/// Scenario: `file_text`, and `file_text_within` with a most of 64 bytes, each read a file of text, an empty file, a file that is not there, a path under a file, the tests' folder, a file that is not UTF-8, and a file that no one may read, which is let be read again once it has been tried. That last needs a user whom the system holds to a file's mode, and so not root.
///
/// Expected behavior:
/// - the file of text is its text whole, and the empty file the empty text;
/// - the file that is not there and the path under a file are `NoFile`;
/// - the folder is `Unreadable` as a folder, and the file that is not UTF-8 `Unreadable` as not UTF-8;
/// - the file that no one may read is `ReadRefused`, with what the system says;
/// - each with the path that was read, and `file_text_within` gives what `file_text` gives.
#[test]
fn a_file_that_gives_no_text_is_said_by_why() {
    let text = written("text.toml", b"listen = 1");
    let empty = written("empty.toml", b"");
    let missing = folder().join("missing.toml");
    let under = text.join("settings.toml");
    let not_utf8 = written("not-utf8.toml", b"mode = \"\xff\"");
    let shut = written("shut.toml", b"mode = \"development\"");
    std::fs::set_permissions(&shut, Permissions::from_mode(0o000)).unwrap();

    let read = |path: &Path| {
        let whole = file_text(path);
        assert_eq!(
            file_text_within(path, 64),
            whole.clone().map(Some),
            "{path:?}"
        );
        whole
    };
    let refused = read(&shut);
    std::fs::set_permissions(&shut, Permissions::from_mode(0o600)).unwrap();

    assert_eq!(read(&text), Ok("listen = 1".to_owned()));
    assert_eq!(read(&empty), Ok(String::new()));
    for path in [&missing, &under] {
        let no_file = NotText::NoFile(NoFile { path: at(path) });
        assert_eq!(read(path), Err(no_file));
    }
    let tests = folder();
    let folder_read = FileUnreadable::Folder { path: at(&tests) };
    assert_eq!(read(&tests), Err(NotText::Unreadable(folder_read)));
    let not_utf8_read = FileUnreadable::NotUtf8 {
        path: at(&not_utf8),
    };
    assert_eq!(read(&not_utf8), Err(NotText::Unreadable(not_utf8_read)));
    assert!(matches!(
        refused,
        Err(NotText::ReadRefused(refused)) if refused.path == at(&shut) && !refused.why.is_empty()
    ));
}

/// A file is read within its most, and a file of one byte past its most gives none.
///
/// Scenario: `file_text_within` reads a file of 8 bytes, with a most of 8, then of 7.
///
/// Expected behavior:
/// - with a most of 8, the text is the file's whole;
/// - with a most of 7, there is none.
#[test]
fn a_file_is_read_within_its_most_and_none_past_it() {
    let eight = written("eight.toml", b"listen=1");

    assert_eq!(file_text_within(&eight, 8), Ok(Some("listen=1".to_owned())));
    assert_eq!(file_text_within(&eight, 7), Ok(None));
}

/// A stream that fails after it gave some bytes is said by what the system said of the failure, and nothing that it gave is kept.
///
/// Scenario: `read_within` reads, with a most of 64 bytes, a stream that gives four bytes and then fails.
///
/// Expected behavior:
/// - the read fails, with the stream's own words, "the disk is gone".
#[test]
fn a_stream_that_fails_after_some_bytes_is_said_by_its_failure() {
    let failed = read_within(Failing { gave: false }, 64).unwrap_err();

    assert_eq!(failed.to_string(), "the disk is gone");
}

/// A file of TOML is read as its table, its keys in the order written; a text that is no TOML says where it stops being TOML, by its line and its column in code points.
///
/// Scenario: `file_toml` reads a file that writes `project = 1` and then `[[workers]]` with a `command`; then a file whose first line ends at a carriage return and a line feed, its second at a line feed, and whose third writes `"é" = ` and nothing after it; then a file that is not there.
///
/// Expected behavior:
/// - the first is a table of `project` and then `workers`, in that order;
/// - the second is `file_unreadable` of `not_toml`, at line 3, column 7, after the `é` that counts as one, where the value is missing, with its path;
/// - the third is `no_file`, with its path.
#[test]
fn a_file_of_toml_is_read_as_its_table_and_otherwise_says_where_it_stops() {
    let toml = written(
        "project.toml",
        b"project = 1\n\n[[workers]]\ncommand = [\"./worker\"]\n",
    );
    let broken = written("broken.toml", "a = 1\r\nb = 2\n\"\u{e9}\" = ".as_bytes());
    let gone = folder().join("gone.toml");

    let table = file_toml(&toml).unwrap();
    let keys: Vec<&String> = table.keys().collect();
    assert_eq!(keys, ["project", "workers"]);
    assert_eq!(
        file_toml(&broken),
        Err(NotText::Unreadable(FileUnreadable::NotToml {
            path: at(&broken),
            line: NonZeroU32::new(3).unwrap(),
            column: NonZeroU32::new(7).unwrap(),
        }))
    );
    assert_eq!(
        file_toml(&gone),
        Err(NotText::NoFile(NoFile { path: at(&gone) }))
    );
}

/// The one folder that a leaf takes is the folder named, read from the folder that the program was started in where it is relative, or that folder itself, as the system resolves it; a file there is `invalid_argument` of `folder`, and nothing there `no_file`.
///
/// Scenario: in a folder of its own, `one_folder` is given a link to that folder, an absolute path, none, a file, a name that is not there and a path under the file, each read from that folder; then a relative name and none, where the folder that the program was started in is gone.
///
/// Expected behavior:
/// - the link, the absolute path and none are the folder as the system resolves it;
/// - the file is `invalid_argument` of `folder`, which is to be `a folder`, with no valid values;
/// - the name that is not there and the path under the file are `no_file`, each with the path as it was read from the folder;
/// - where the folder is gone, the relative name is `no_file` of the name as it was given, and none of `.`.
#[test]
fn one_folder_is_the_folder_named_as_the_system_resolves_it() {
    let own = folder().join(format!("{}-one-folder", std::process::id()));
    let _ = std::fs::remove_dir_all(&own);
    std::fs::create_dir(&own).unwrap();
    std::os::unix::fs::symlink(&own, own.join("linked")).unwrap();
    std::fs::write(own.join("file"), b"").unwrap();
    let resolved_own = std::fs::canonicalize(&own).unwrap();
    let started = || Some(own.clone());
    let gone = || None;

    let taken = [Some(Path::new("linked")), Some(own.as_path()), None]
        .map(|named| one_folder(named, &started));
    let file = one_folder(Some(Path::new("file")), &started);
    let missing =
        ["missing", "file/under"].map(|named| one_folder(Some(Path::new(named)), &started));
    let unstarted = [Some(Path::new("missing")), None].map(|named| one_folder(named, &gone));

    assert_eq!(
        taken,
        [
            Ok(resolved_own.clone()),
            Ok(resolved_own.clone()),
            Ok(resolved_own)
        ]
    );
    assert_eq!(
        file,
        Err(ProgramRefusal::InvalidArgument(InvalidArgument {
            argument: "folder".to_owned(),
            expected: "a folder".to_owned(),
            valid: None,
        }))
    );
    assert_eq!(
        missing,
        ["missing", "file/under"].map(|named| Err(ProgramRefusal::NoFile(NoFile {
            path: at(&own.join(named)),
        })))
    );
    assert_eq!(
        unstarted,
        ["missing", "."].map(|named| Err(ProgramRefusal::NoFile(NoFile {
            path: named.to_owned(),
        })))
    );
}
