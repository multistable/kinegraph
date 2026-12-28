// SPDX-License-Identifier: Apache-2.0
//! What `check` judges of the documents that it took (command line §5, §8, document §7, manifest §5): every finding of every document in `document_refused`, file by file, each with its file's path as the system resolves it, and each document read, and checked, at its path as the system resolves it, beside the lock file of its own folder, whose findings stand among them.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;

use output::{Checked, FileRefused, FileUnreadable, ProgramRefusal};

use crate::aids::{LOCK, at, checked, coloured, found, plain, refunding, written};
use crate::shared::folder;

/// A document with findings is refused as `document_refused`, with how many there are and every one, each holding as `file` its file's path as the system resolves it, with its line and its column.
///
/// Scenario: a folder holds a document with a field that it does not take, `colour`, and one that the check refuses nothing in; `check` is given the folder.
///
/// Expected behavior:
/// - it is refused as `document_refused`, of one finding, `field_not_taken`, in the first document's file, at line 1 and column 2.
#[test]
fn a_document_with_findings_is_refused_with_each_finding() {
    let folder = folder("adwfirwef");
    let refunds = written(&folder, "refunds.workflow.json", coloured("refunds"));
    written(&folder, "plain.workflow.json", plain("plain"));

    let refused = checked(&[&folder], &folder).unwrap_err();

    assert_eq!(
        found(&refused),
        (1, vec![(at(&refunds), "field_not_taken")])
    );
    let ProgramRefusal::DocumentRefused(refused) = refused else {
        panic!("not document_refused: {refused:?}");
    };
    let location = refused.findings[0].location.as_ref().unwrap();
    assert_eq!((location.line.get(), location.column.get()), (1, 2));
}

/// A file that is not JSON is a document that the check refuses, with the finding of where it stops being JSON.
///
/// Scenario: `check` is given `refunds.workflow.json`, which holds `{`.
///
/// Expected behavior:
/// - it is refused as `document_refused`, of one finding, `not_json`, in that file.
#[test]
fn a_file_that_is_no_json_is_refused_with_its_finding() {
    let folder = folder("aftinjirwif");
    let refunds = written(&folder, "refunds.workflow.json", "{");

    let refused = checked(&[&refunds], &folder).unwrap_err();

    assert_eq!(found(&refused), (1, vec![(at(&refunds), "not_json")]));
}

/// The findings of several documents come file by file, in the order of the files' paths as text, whatever the order of the paths given.
///
/// Scenario: folders `z` and `a` each hold a document with a finding; `check` is given `z`, then `a`.
///
/// Expected behavior:
/// - two findings, `a`'s document's first, then `z`'s.
#[test]
fn findings_come_file_by_file_in_the_order_of_their_paths() {
    let folder = folder("fcfbfitootp");
    let last = written(&folder, "z/z.workflow.json", coloured("z"));
    let first = written(&folder, "a/a.workflow.json", coloured("a"));

    let refused = checked(&[&folder.join("z"), &folder.join("a")], &folder).unwrap_err();

    let expected = vec![
        (at(&first), "field_not_taken"),
        (at(&last), "field_not_taken"),
    ];
    assert_eq!(found(&refused), (2, expected));
}

/// A document is checked beside the lock file of its own folder, and beside none where that folder holds none: never beside the lock file of the folder in which the program was started.
///
/// Scenario: a document that names `shop.refund@1` stands in a folder with a lock file that holds its manifest, and the same in a folder with no lock file, while the folder in which the program was started holds that lock file; `check` is given each folder.
///
/// Expected behavior:
/// - beside its folder's lock file, it checked one document;
/// - in the folder with none, it is refused as `document_refused`, of one finding, `no_manifest`, in the document's file.
#[test]
fn a_document_is_checked_beside_the_lock_file_of_its_own_folder() {
    let folder = folder("adicbtlfoiof");
    written(&folder, "kinds.lock.json", LOCK);
    let locked = folder.join("locked");
    written(&locked, "refunds.workflow.json", refunding("refunds"));
    written(&locked, "kinds.lock.json", LOCK);
    let bare = written(&folder, "bare/refunds.workflow.json", refunding("refunds"));

    let beside = checked(&[&locked], &folder);
    let refused = checked(&[&folder.join("bare")], &folder).unwrap_err();

    assert_eq!(
        beside,
        Ok(Checked {
            documents: std::num::NonZeroU32::new(1).unwrap()
        })
    );
    assert_eq!(found(&refused), (1, vec![(at(&bare), "no_manifest")]));
}

/// What the check refuses in a lock file is among the findings of `document_refused`, at the lock file's path, once, however many documents of its folder are checked beside it.
///
/// Scenario: a folder holds two documents and a lock file that holds `{"lock":1}`, which lacks `kinds`; `check` is given the folder.
///
/// Expected behavior:
/// - it is refused as `document_refused`, whose findings are each at the lock file's path, and as many as the check finds in that lock file alone.
#[test]
fn a_lock_file_that_the_check_refuses_gives_its_findings_once() {
    let folder = folder("alfttcrgifo");
    written(&folder, "a.workflow.json", plain("a"));
    written(&folder, "b.workflow.json", plain("b"));
    let lock = written(&folder, "kinds.lock.json", r#"{"lock":1}"#);
    let alone =
        check::parse(r#"{"lock":1}"#, None).and_then(|parsed| check::check_lock_file(&parsed));

    let (count, findings) = found(&checked(&[&folder], &folder).unwrap_err());

    let in_lock = alone.unwrap_err().len();
    assert!(in_lock > 0);
    assert_eq!(usize::try_from(count).unwrap(), in_lock);
    assert!(
        findings.iter().all(|(file, _)| *file == at(&lock)),
        "{findings:?}"
    );
}

/// A lock file that stands beside a document and is not text is refused as `file_unreadable`, with its path.
///
/// Scenario: a folder holds a document and a lock file whose bytes are not UTF-8; `check` is given the folder.
///
/// Expected behavior:
/// - it is refused as `file_unreadable`, `not_utf8`, of the lock file's path.
#[test]
fn a_lock_file_that_is_not_text_is_refused_with_its_path() {
    let folder = folder("alftintirwip");
    written(&folder, "refunds.workflow.json", plain("refunds"));
    let lock = written(&folder, "kinds.lock.json", [0xff]);

    let ran = checked(&[&folder], &folder);

    let unreadable = FileUnreadable::NotUtf8 { path: at(&lock) };
    assert_eq!(ran, Err(ProgramRefusal::FileUnreadable(unreadable)));
}

/// A folder's lock file is read once, by the folder that the system resolves its documents' paths to, so its findings stand once where two paths reach that folder; they stand at its path under that folder.
///
/// Scenario: a folder `l` holds two documents, a folder `x` and a lock file that holds `{"lock":1}`, which lacks `kinds`; `check` is given `l/a.workflow.json` and `l/x/../b.workflow.json`.
///
/// Expected behavior:
/// - it is refused as `document_refused`, whose findings are each at `l/kinds.lock.json`, and as many as the check finds in that lock file alone.
#[test]
fn a_folder_reached_two_ways_gives_its_lock_file_s_findings_once() {
    let folder = folder("afrtwgilfsfo");
    let first = written(&folder, "l/a.workflow.json", plain("a"));
    written(&folder, "l/b.workflow.json", plain("b"));
    std::fs::create_dir(folder.join("l/x")).unwrap();
    let lock = written(&folder, "l/kinds.lock.json", r#"{"lock":1}"#);
    let around = folder.join("l/x/../b.workflow.json");
    let alone =
        check::parse(r#"{"lock":1}"#, None).and_then(|parsed| check::check_lock_file(&parsed));

    let (count, findings) = found(&checked(&[&first, &around], &folder).unwrap_err());

    let in_lock = alone.unwrap_err().len();
    assert_eq!(usize::try_from(count).unwrap(), in_lock);
    assert!(
        findings.iter().all(|(file, _)| *file == at(&lock)),
        "{findings:?}"
    );
}

/// A document's own folder is the folder of its path as the system resolves it: a document that a symbolic link in another folder reaches is checked beside the lock file of the folder that holds the file, whichever path gives it first.
///
/// Scenario: a folder `a` holds a lock file with the manifest of `shop.refund@1`, and `r.workflow.json`, a symbolic link to `refunds.workflow.json` of a folder `b`, a document that names that kind; `b` holds no lock file; `check` is given `a` then `b`, and `b` then `a`.
///
/// Expected behavior:
/// - given `a` then `b`, it is refused as `document_refused`, of one finding, `no_manifest`, in `b`'s document's file;
/// - given `b` then `a`, it answers the same.
#[test]
fn a_document_that_a_link_reaches_is_checked_beside_the_lock_file_of_the_file_s_folder() {
    let folder = folder("adtalricbtlfotfsf");
    let a = folder.join("a");
    written(&a, "kinds.lock.json", LOCK);
    let document = written(&folder, "b/refunds.workflow.json", refunding("refunds"));
    std::os::unix::fs::symlink(&document, a.join("r.workflow.json")).unwrap();
    let b = folder.join("b");

    let link_first = checked(&[&a, &b], &folder);
    let file_first = checked(&[&b, &a], &folder);

    let refused = link_first.clone().unwrap_err();
    assert_eq!(found(&refused), (1, vec![(at(&document), "no_manifest")]));
    assert_eq!(file_first, link_first);
}

/// A document that a symbolic link reaches, and whose bytes are not text, is refused at its path as the system resolves it, whichever path gives it first.
///
/// Scenario: a folder `a` holds `r.workflow.json`, a symbolic link to `refunds.workflow.json` of a folder `b`, whose bytes are not UTF-8; `check` is given `a` then `b`, and `b` then `a`.
///
/// Expected behavior:
/// - given `a` then `b`, it is refused as `file_unreadable`, `not_utf8`, of `b`'s document's path;
/// - given `b` then `a`, it is refused the same.
#[test]
fn a_document_that_a_link_reaches_and_that_is_not_text_is_refused_at_its_resolved_path() {
    let folder = folder("adtlrintr");
    let a = folder.join("a");
    std::fs::create_dir(&a).unwrap();
    let document = written(&folder, "b/refunds.workflow.json", [0xff]);
    std::os::unix::fs::symlink(&document, a.join("r.workflow.json")).unwrap();
    let b = folder.join("b");

    let link_first = checked(&[&a, &b], &folder);
    let file_first = checked(&[&b, &a], &folder);

    let unreadable = FileUnreadable::NotUtf8 {
        path: at(&document),
    };
    assert_eq!(link_first, Err(ProgramRefusal::FileUnreadable(unreadable)));
    assert_eq!(file_first, link_first);
}

/// A lock file that the system refuses to read is refused as `read_refused`, with its path and what the system said.
///
/// Scenario: a folder holds a document and a lock file that no one may read; `check` is given the folder.
///
/// Expected behavior:
/// - it is refused as `read_refused` of the lock file's path, with what the system said.
#[test]
fn a_lock_file_that_the_system_refuses_to_read_is_refused_with_its_path() {
    let folder = folder("alfttsrtrirwip");
    written(&folder, "refunds.workflow.json", plain("refunds"));
    let lock = written(&folder, "kinds.lock.json", LOCK);
    std::fs::set_permissions(&lock, Permissions::from_mode(0o000)).unwrap();

    let ran = checked(&[&folder], &folder);
    std::fs::set_permissions(&lock, Permissions::from_mode(0o600)).unwrap();

    assert!(
        matches!(
            &ran,
            Err(ProgramRefusal::ReadRefused(FileRefused { path, why })) if *path == at(&lock) && !why.is_empty()
        ),
        "{ran:?}"
    );
}
