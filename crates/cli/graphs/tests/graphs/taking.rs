// SPDX-License-Identifier: Apache-2.0
//! What `check` takes of the paths that it is given (command line §8): a file whatever its name, a folder's documents in the order of their names and none of a folder beneath, the folder in which the program was started where it is given none, a document that two paths give once, where the system resolves both to one path, through a symbolic link or `..` too, each path read in its turn, in the order given, before anything is judged, a folder that the system refuses to list, named as the system resolves it, and a folder's entry that the system refuses to say anything of in its place among the folder's files.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use output::{Checked, FileRefused, FileUnreadable, NoFile, ProgramRefusal};

use crate::aids::{at, checked, coloured, plain, written};
use crate::shared::folder;

/// A file that `check` is given is a document, whatever its name.
///
/// Scenario: a document is written as `notes.json`, a name that does not end in `.workflow.json`, and `check` is given that file.
///
/// Expected behavior:
/// - it checked one document.
#[test]
fn a_file_is_checked_whatever_its_name() {
    let folder = folder("aficwin");
    let notes = written(&folder, "notes.json", plain("notes"));

    let ran = checked(&[&notes], &folder);

    assert_eq!(
        ran,
        Ok(Checked {
            documents: std::num::NonZeroU32::new(1).unwrap()
        })
    );
}

/// Of a folder, `check` takes as its documents the files whose names end in `.workflow.json`, and no other file and no folder.
///
/// Scenario: a folder holds two documents, `a.workflow.json` and `b.workflow.json`, beside `notes.json` and `a.scenario.json`, which are not JSON, and a folder named `c.workflow.json`; `check` is given the folder.
///
/// Expected behavior:
/// - it checked two documents, and found nothing in the files that are not JSON.
#[test]
fn a_folder_s_documents_are_its_files_whose_names_end_in_workflow_json() {
    let folder = folder("afsdaifwneiwj");
    written(&folder, "a.workflow.json", plain("a"));
    written(&folder, "b.workflow.json", plain("b"));
    written(&folder, "notes.json", "{");
    written(&folder, "a.scenario.json", "{");
    std::fs::create_dir(folder.join("c.workflow.json")).unwrap();

    let ran = checked(&[&folder], &folder);

    assert_eq!(
        ran,
        Ok(Checked {
            documents: std::num::NonZeroU32::new(2).unwrap()
        })
    );
}

/// `check` reads no folder beneath one that it is given.
///
/// Scenario: a folder holds one document, and a folder beneath it holds `broken.workflow.json`, which is not JSON; `check` is given the first folder.
///
/// Expected behavior:
/// - it checked one document.
#[test]
fn a_folder_beneath_is_not_read() {
    let folder = folder("afbinr");
    written(&folder, "refunds.workflow.json", plain("refunds"));
    written(&folder, "beneath/broken.workflow.json", "{");

    let ran = checked(&[&folder], &folder);

    assert_eq!(
        ran,
        Ok(Checked {
            documents: std::num::NonZeroU32::new(1).unwrap()
        })
    );
}

/// A folder's documents are read in the order of their names, byte by byte, so the first of them that is refused refuses the invocation.
///
/// Scenario: a folder holds `a.workflow.json`, `Z.workflow.json` and `0.workflow.json`, written in that order, of which `a` and `Z` are not UTF-8; `check` is given the folder.
///
/// Expected behavior:
/// - it is refused as `file_unreadable`, `not_utf8`, of `Z.workflow.json`: byte by byte `0` comes first and is read, then `Z` before `a`, which it would not where case were not told apart.
#[test]
fn a_folder_s_documents_are_read_in_the_order_of_their_names() {
    let folder = folder("afsdaritootn");
    written(&folder, "a.workflow.json", [0xff]);
    let first = written(&folder, "Z.workflow.json", [0xff]);
    written(&folder, "0.workflow.json", plain("zero"));

    let ran = checked(&[&folder], &folder);

    let unreadable = FileUnreadable::NotUtf8 { path: at(&first) };
    assert_eq!(ran, Err(ProgramRefusal::FileUnreadable(unreadable)));
}

/// `check` takes every path that it is given, and a document that two paths give is taken once.
///
/// Scenario: `check` is given a folder of two documents, a document of another folder, and again one of the first folder's documents, by its own path.
///
/// Expected behavior:
/// - it checked three documents.
#[test]
fn several_paths_are_each_taken_and_a_document_that_two_give_is_taken_once() {
    let folder = folder("spaetaadttgito");
    let first = folder.join("first");
    let again = written(&first, "a.workflow.json", plain("a"));
    written(&first, "b.workflow.json", plain("b"));
    let other = written(&folder, "second/c.workflow.json", plain("c"));

    let ran = checked(&[&first, &other, &again], &folder);

    assert_eq!(
        ran,
        Ok(Checked {
            documents: std::num::NonZeroU32::new(3).unwrap()
        })
    );
}

/// Given no path, `check` works on the folder in which the program was started, and reads a relative path from it.
///
/// Scenario: the folder in which the program was started holds two documents and a folder `refunds` with one; `check` is given no path, then the relative path `refunds`.
///
/// Expected behavior:
/// - given no path, it checked two documents;
/// - given `refunds`, it checked one.
#[test]
fn given_no_path_the_folder_in_which_the_program_was_started_is_checked() {
    let folder = folder("gnptfiwtpwsic");
    written(&folder, "a.workflow.json", plain("a"));
    written(&folder, "b.workflow.json", plain("b"));
    written(&folder, "refunds/refunds.workflow.json", plain("refunds"));

    let none = checked(&[], &folder);
    let relative = checked(&[std::path::Path::new("refunds")], &folder);

    assert_eq!(
        none,
        Ok(Checked {
            documents: std::num::NonZeroU32::new(2).unwrap()
        })
    );
    assert_eq!(
        relative,
        Ok(Checked {
            documents: std::num::NonZeroU32::new(1).unwrap()
        })
    );
}

/// A folder that holds no document is refused as `no_file`, with the folder's path.
///
/// Scenario: `check` is given a folder that holds `notes.json` alone.
///
/// Expected behavior:
/// - it is refused as `no_file` of the folder's path.
#[test]
fn a_folder_that_holds_no_document_is_no_file_with_its_path() {
    let folder = folder("afthndinfwip");
    written(&folder, "notes.json", plain("notes"));

    let ran = checked(&[&folder], &folder);

    let no_file = NoFile { path: at(&folder) };
    assert_eq!(ran, Err(ProgramRefusal::NoFile(no_file)));
}

/// A folder that holds no document, named as `.` or through a link, is refused as `no_file` with the folder's path as the system resolves it.
///
/// Scenario: a folder holds the folder `empty`, which holds nothing, and `linked`, a link to `empty`; `check` is given `.` from inside `empty`, then `linked` from the first folder.
///
/// Expected behavior:
/// - each is refused as `no_file` of `empty`'s path as the system resolves it, with no `.` and no link.
#[test]
fn a_folder_named_as_dot_or_through_a_link_is_no_file_as_the_system_resolves_it() {
    let folder = folder("afnadoatlinfatsri");
    let empty = folder.join("empty");
    std::fs::create_dir(&empty).unwrap();
    std::os::unix::fs::symlink(&empty, folder.join("linked")).unwrap();

    let dot = checked(&[Path::new(".")], &empty);
    let linked = checked(&[Path::new("linked")], &folder);

    let no_file = ProgramRefusal::NoFile(NoFile {
        path: at(&std::fs::canonicalize(&empty).unwrap()),
    });
    assert_eq!(dot, Err(no_file.clone()));
    assert_eq!(linked, Err(no_file));
}

/// A folder that may be entered and not listed, named as `.` or through a link, is refused as `read_refused` with the folder's path as the system resolves it, and what the system said.
///
/// Scenario: a folder holds the folder `locked`, which its owner may search and not list, and `linked`, a link to `locked`; `check` is given `.` from inside `locked`, then `linked` from the first folder. The test needs a user whom the system holds to a folder's mode, and so not root: where `locked` can be listed all the same, it fails, and says so.
///
/// Expected behavior:
/// - each is refused as `read_refused` of `locked`'s path as the system resolves it, with no `.` and no link, and with what the system said.
#[test]
fn a_folder_that_may_be_entered_and_not_listed_is_read_refused_as_the_system_resolves_it() {
    let folder = folder("aftmbeanlirratsri");
    let locked = folder.join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::os::unix::fs::symlink(&locked, folder.join("linked")).unwrap();
    let resolved = at(&std::fs::canonicalize(&locked).unwrap());
    std::fs::set_permissions(&locked, Permissions::from_mode(0o300)).unwrap();

    let listed = std::fs::read_dir(&locked).is_ok();
    let dot = checked(&[Path::new(".")], &locked);
    let linked = checked(&[Path::new("linked")], &folder);
    std::fs::set_permissions(&locked, Permissions::from_mode(0o700)).unwrap();

    assert!(
        !listed,
        "the test needs a user whom the system holds to a folder's mode, and so not root"
    );
    for ran in [dot, linked] {
        assert!(
            matches!(
                &ran,
                Err(ProgramRefusal::ReadRefused(FileRefused { path, why })) if *path == resolved && !why.is_empty()
            ),
            "{ran:?}"
        );
    }
}

/// A path where nothing stands is refused as `no_file`, with the path as the system resolves it; and every path is read before anything is judged, so it refuses the invocation wherever a document with findings stands.
///
/// Scenario: `check` is given the relative path `missing`, where nothing stands; then a folder whose document has a finding, and `missing` after it.
///
/// Expected behavior:
/// - each is refused as `no_file` of `missing` read from the folder in which the program was started.
#[test]
fn a_path_where_nothing_stands_is_no_file_and_refuses_before_anything_is_judged() {
    let folder = folder("apwnsinfarbaij");
    let found = folder.join("found");
    written(&found, "refunds.workflow.json", coloured("refunds"));
    let missing = std::path::Path::new("missing");

    let alone = checked(&[missing], &folder);
    let after = checked(&[&found, missing], &folder);

    let no_file = ProgramRefusal::NoFile(NoFile {
        path: at(&folder.join("missing")),
    });
    assert_eq!(alone, Err(no_file.clone()));
    assert_eq!(after, Err(no_file));
}

/// Each path is read in its turn, its documents and their lock file, before the next is taken, so an earlier path that is not read refuses the invocation before a later one where nothing stands.
///
/// Scenario: `check` is given a file whose bytes are not UTF-8, then `missing`, where nothing stands; then a folder whose lock file's bytes are not UTF-8, then `missing`.
///
/// Expected behavior:
/// - the first is refused as `file_unreadable`, `not_utf8`, of the file;
/// - the second as `file_unreadable`, `not_utf8`, of the folder's lock file.
#[test]
fn an_earlier_path_that_is_not_read_refuses_before_a_later_one_where_nothing_stands() {
    let folder = folder("aeptinrrbaloewns");
    let bytes = written(&folder, "bytes.json", [0xff]);
    let locked = folder.join("locked");
    written(&locked, "refunds.workflow.json", plain("refunds"));
    let lock = written(&locked, "kinds.lock.json", [0xff]);
    let missing = std::path::Path::new("missing");

    let file_first = checked(&[&bytes, missing], &folder);
    let lock_first = checked(&[&locked, missing], &folder);

    let unreadable = |path| ProgramRefusal::FileUnreadable(FileUnreadable::NotUtf8 { path });
    assert_eq!(file_first, Err(unreadable(at(&bytes))));
    assert_eq!(lock_first, Err(unreadable(at(&lock))));
}

/// A folder's lock file is read after the first document of that folder, so that document, where it is not read, refuses the invocation before the lock file does.
///
/// Scenario: a folder holds one document and a lock file, the bytes of neither of which are UTF-8; `check` is given the folder.
///
/// Expected behavior:
/// - it is refused as `file_unreadable`, `not_utf8`, of the document.
#[test]
fn a_folder_s_lock_file_is_read_after_its_first_document() {
    let folder = folder("afslfiraifd");
    let document = written(&folder, "refunds.workflow.json", [0xff]);
    written(&folder, "kinds.lock.json", [0xff]);

    let ran = checked(&[&folder], &folder);

    let unreadable = FileUnreadable::NotUtf8 {
        path: at(&document),
    };
    assert_eq!(ran, Err(ProgramRefusal::FileUnreadable(unreadable)));
}

/// A document that two paths give is taken once where the system resolves both to one path, through `..` or through a symbolic link to its folder, whatever the paths' texts.
///
/// Scenario: a folder `d` holds one document, and `link` is a symbolic link to `d`; `check` is given `d/a.workflow.json` and `d/../d/a.workflow.json`, then `d/a.workflow.json` and `link/a.workflow.json`.
///
/// Expected behavior:
/// - each time, it checked one document.
#[test]
fn a_document_that_two_paths_give_through_a_link_or_dot_dot_is_taken_once() {
    let folder = folder("adttpgtalodditao");
    let document = written(&folder, "d/a.workflow.json", plain("a"));
    std::os::unix::fs::symlink(folder.join("d"), folder.join("link")).unwrap();
    let up = folder.join("d/../d/a.workflow.json");
    let linked = folder.join("link/a.workflow.json");

    let through_up = checked(&[&document, &up], &folder);
    let through_link = checked(&[&document, &linked], &folder);

    assert_eq!(
        through_up,
        Ok(Checked {
            documents: std::num::NonZeroU32::new(1).unwrap()
        })
    );
    assert_eq!(
        through_link,
        Ok(Checked {
            documents: std::num::NonZeroU32::new(1).unwrap()
        })
    );
}

/// A path that goes through a file, as though it were a folder, is refused as `no_file`, with that path.
///
/// Scenario: a folder holds one document; `check` is given the document's path followed by `/x`.
///
/// Expected behavior:
/// - it is refused as `no_file` of that path.
#[test]
fn a_path_through_a_file_is_no_file_with_that_path() {
    let folder = folder("aptafinfwtp");
    let document = written(&folder, "a.workflow.json", plain("a"));
    let through = document.join("x");

    let ran = checked(&[&through], &folder);

    let no_file = NoFile { path: at(&through) };
    assert_eq!(ran, Err(ProgramRefusal::NoFile(no_file)));
}

/// A file of a folder that the system refuses to say anything of is refused as `read_refused`, as its path given by itself is, with what the system said: a folder that can be listed and not searched does not hide its documents.
///
/// Scenario: a folder `shut` holds one document, and may be listed by anyone but searched by no one; `check` is given `shut`, then the document's own path.
///
/// Expected behavior:
/// - given `shut`, it is refused as `read_refused` of the document's path, with what the system said;
/// - given the document's own path, it is refused the same.
#[test]
fn a_document_of_a_folder_that_can_be_listed_and_not_searched_is_read_refused() {
    let folder = folder("adoaftcblanasirr");
    let shut = folder.join("shut");
    let document = written(&shut, "refunds.workflow.json", plain("refunds"));
    std::fs::set_permissions(&shut, Permissions::from_mode(0o400)).unwrap();

    let of_folder = checked(&[&shut], &folder);
    let by_itself = checked(&[&document], &folder);
    std::fs::set_permissions(&shut, Permissions::from_mode(0o700)).unwrap();

    assert!(
        matches!(
            &of_folder,
            Err(ProgramRefusal::ReadRefused(FileRefused { path, why })) if *path == at(&document) && !why.is_empty()
        ),
        "{of_folder:?}"
    );
    assert_eq!(of_folder, by_itself);
}

/// A ring of symbolic links under a document's name in a folder is refused as `read_refused`, as its path given by itself is, with what the system said: it is not passed over.
///
/// Scenario: a folder holds `ring.workflow.json`, a symbolic link to `back`, which is a symbolic link to `ring.workflow.json`; `check` is given the folder, then `ring.workflow.json` by its own path.
///
/// Expected behavior:
/// - given the folder, it is refused as `read_refused` of `ring.workflow.json`'s path, with what the system said;
/// - given `ring.workflow.json` by its own path, it is refused the same.
#[test]
fn a_ring_of_links_under_a_document_s_name_in_a_folder_is_read_refused() {
    let folder = folder("arolualdsniafirr");
    let ring = folder.join("ring.workflow.json");
    std::os::unix::fs::symlink("back", &ring).unwrap();
    std::os::unix::fs::symlink("ring.workflow.json", folder.join("back")).unwrap();

    let of_folder = checked(&[&folder], &folder);
    let by_itself = checked(&[&ring], &folder);

    assert!(
        matches!(
            &of_folder,
            Err(ProgramRefusal::ReadRefused(FileRefused { path, why })) if *path == at(&ring) && !why.is_empty()
        ),
        "{of_folder:?}"
    );
    assert_eq!(of_folder, by_itself);
}
/// A folder's entry that the system refuses to say anything of stands in its place among the folder's files: it does not hide an earlier file that gives no text, and a later one does not hide it.
///
/// Scenario: a first folder holds `a.workflow.json`, whose bytes are not UTF-8, and `ring.workflow.json`, a ring of symbolic links; a second holds a document `a.workflow.json` that the check takes, the same ring, and `z.workflow.json`, whose bytes are not UTF-8; `check` is given each folder.
///
/// Expected behavior:
/// - the first is refused as `file_unreadable`, `not_utf8`, of `a.workflow.json`;
/// - the second as `read_refused` of `ring.workflow.json`, with what the system said.
#[test]
fn a_refused_entry_of_a_folder_stands_in_its_place_among_its_files() {
    let folder = folder("areisip");
    let ring = |at: &std::path::Path| {
        std::os::unix::fs::symlink("back", at.join("ring.workflow.json")).unwrap();
        std::os::unix::fs::symlink("ring.workflow.json", at.join("back")).unwrap();
        at.join("ring.workflow.json")
    };
    let (first, second) = (folder.join("first"), folder.join("second"));
    let bytes = written(&first, "a.workflow.json", [0xff]);
    ring(&first);
    written(&second, "a.workflow.json", plain("a"));
    let later = ring(&second);
    written(&second, "z.workflow.json", [0xff]);

    let of_first = checked(&[&first], &folder);
    let of_second = checked(&[&second], &folder);

    let unreadable = FileUnreadable::NotUtf8 { path: at(&bytes) };
    assert_eq!(of_first, Err(ProgramRefusal::FileUnreadable(unreadable)));
    assert!(
        matches!(
            &of_second,
            Err(ProgramRefusal::ReadRefused(FileRefused { path, why })) if *path == at(&later) && !why.is_empty()
        ),
        "{of_second:?}"
    );
}
