// SPDX-License-Identifier: Apache-2.0
//! `kinds list` and `kinds show`: the manifests of a folder's lock file, a page at a time in the order of kind and then of version, or one whole; and what each refuses.

use std::fs;
use std::path::Path;

use kinegraph_cli_graphs::Leaf;
use output::{KindFrom, NoKind, ProgramRefusal};
use serde_json::{Value, json};

use crate::kinds::{effect, listed, lock, process, shown};
use crate::shared::folder;

/// Returns the folder of the test `name`'s own, whose lock file holds `shop.b@1`, `shop.a@2` and `shop.a@10`, written in that order.
fn three(name: &str) -> std::path::PathBuf {
    let folder = folder(name);
    let manifests = [
        effect("shop.b", "1", "Bee."),
        process("shop.a", "2"),
        effect("shop.a", "10", &"d".repeat(130)),
    ];
    fs::write(folder.join("kinds.lock.json"), lock(&manifests)).unwrap();
    folder
}

/// Returns the kinds, each with its version, of a page, and its `next`, and the commands of its next actions.
fn named(
    listed: &kinegraph_cli_graphs::Listed,
    kept: usize,
) -> (Vec<String>, Option<String>, Vec<String>) {
    let (page, actions) = listed.page(kept);
    let kinds = (page.kinds.iter())
        .map(|item| format!("{}@{}", item.kind.0, item.version.0))
        .collect();
    let commands = actions.into_iter().map(|action| action.command).collect();
    (kinds, page.next.map(|next| next.0), commands)
}

/// The list is in the order of kind and then of version, each compared as text; each item holds what its manifest says of itself, its description carried cut, or none where it holds none.
///
/// Scenario: a folder's lock file holds `shop.b@1`, `shop.a@2`, a process, and `shop.a@10`, whose description is 130 characters; `kinds list` of the folder runs, and its page of all items is taken.
///
/// Expected behavior:
/// - the items are `shop.a@10`, `shop.a@2` and `shop.b@1`, and there is no `next` and no next action;
/// - `shop.a@10` holds the shape `effect`, its description's first 128 characters and `…`, and comes from the lock file;
/// - `shop.a@2` holds the shape `process`, and no description.
#[test]
fn the_list_is_in_the_order_of_kind_and_version_as_text() {
    let folder = three("order");

    let listed = listed(Some(&folder), &json!({}), &folder).unwrap();

    let (page, _) = listed.page(listed.count());
    assert_eq!(
        named(&listed, 3),
        (
            vec![
                "shop.a@10".to_owned(),
                "shop.a@2".to_owned(),
                "shop.b@1".to_owned()
            ],
            None,
            Vec::new()
        )
    );
    let tenth = serde_json::to_value(&page.kinds[0]).unwrap();
    assert_eq!(
        (&tenth["shape"], &tenth["description"], &tenth["from"]),
        (
            &json!("effect"),
            &json!(format!("{}…", "d".repeat(128))),
            &json!("lock")
        )
    );
    assert_eq!(page.kinds[1].description, None);
    assert_eq!(
        (page.kinds[1].shape.as_str(), page.kinds[1].from),
        ("process", KindFrom::Lock)
    );
}

/// A page holds at most `--limit` items, and where more are left, or fewer fit, gives `next`, the last item's kind and version, and a next action that asks for the page after it, of the folder that the leaf read as the system resolves it, as one shell word, whether the caller named it relative to where the program was started or named none; `--after` takes any kind with its version, held or not.
///
/// Scenario: in a folder whose name holds a space and an apostrophe, and which holds three manifests, `kinds list` runs with `--limit 2`, given the folder by its name relative to the folder above it, in which the program was started; then started in the folder itself and given none, with `--limit 2`; then with `--after shop.a@2`; then with `--after shop.a@3`, which the list does not hold; then without a limit, of which a page of one item is taken, as where only one fits the line.
///
/// Expected behavior:
/// - the first page is `shop.a@10` and `shop.a@2`, with `next` `shop.a@2` and the next action `kinegraph kinds list <folder> --limit 2 --after shop.a@2`, the folder as the system resolves it, in single quotes, its apostrophe written `'\''`;
/// - the page of the folder given none has the same next action;
/// - the third and the fourth are `shop.b@1` alone, with no `next`;
/// - the page of one is `shop.a@10`, with `next` `shop.a@10`.
#[test]
fn a_page_gives_next_where_more_are_left_and_after_goes_on_from_any_place() {
    let folder = three("paged it's");
    let (started, name) = (folder.parent().unwrap(), Path::new("paged it's"));

    let first = listed(Some(name), &json!({"limit": 2}), started).unwrap();
    let unnamed = listed(None, &json!({"limit": 2}), &folder).unwrap();
    let after = listed(Some(&folder), &json!({"after": "shop.a@2"}), &folder).unwrap();
    let between = listed(Some(&folder), &json!({"after": "shop.a@3"}), &folder).unwrap();
    let all = listed(Some(&folder), &json!({}), &folder).unwrap();

    let word = fs::canonicalize(&folder)
        .unwrap()
        .to_string_lossy()
        .replace('\'', "'\\''");
    let action = format!("kinegraph kinds list '{word}' --limit 2 --after shop.a@2");
    let paged = (
        vec!["shop.a@10".to_owned(), "shop.a@2".to_owned()],
        Some("shop.a@2".to_owned()),
        vec![action],
    );
    assert_eq!(named(&first, first.count()), paged);
    assert_eq!(named(&unnamed, unnamed.count()), paged);
    for page in [&after, &between] {
        assert_eq!(
            named(page, page.count()),
            (vec!["shop.b@1".to_owned()], None, Vec::new())
        );
    }
    assert_eq!(named(&all, 1).1, Some("shop.a@10".to_owned()));
}

/// A folder with no lock file lists nothing, the folder in which the program was started is the one where none is given, and a lock file that the check refuses is `document_refused`.
///
/// Scenario: `kinds list` is given no folder and started in a folder with no lock file; then a folder whose lock file names a kind with no namespace.
///
/// Expected behavior:
/// - the first page holds no item and no `next`;
/// - the second is `document_refused`, with one finding or more, in the lock file.
#[test]
fn no_lock_file_lists_nothing_and_a_refused_one_is_said() {
    let empty = folder("emptylist");
    let refused = folder("refusedlist");
    fs::write(
        refused.join("kinds.lock.json"),
        lock(&[effect("refund", "1", "R.")]),
    )
    .unwrap();

    let none = listed(None, &json!({}), &empty).unwrap();
    let found = listed(Some(&refused), &json!({}), &empty);

    assert_eq!(named(&none, none.count()), (Vec::new(), None, Vec::new()));
    let Err(ProgramRefusal::DocumentRefused(found)) = found else {
        panic!("{found:?}");
    };
    assert!(
        found.count >= 1
            && found.findings[0]
                .location
                .as_ref()
                .unwrap()
                .file
                .ends_with("kinds.lock.json")
    );
}

/// `kinds show` gives the manifest whole, its digest and where it comes from, and is refused as `no_kind` where the lock file holds none of the kind.
///
/// Scenario: `kinds show shop.a@10` of a folder of three manifests; then `kinds show shop.a@3`.
///
/// Expected behavior:
/// - the first holds the manifest as the lock file writes it, a digest of `sha256:` and 64 digits, and `lock`;
/// - the second is `no_kind`, of `shop.a@3`.
#[test]
fn show_gives_a_manifest_whole_or_no_kind() {
    let folder = three("shown");

    let tenth = shown("shop.a@10", &folder).unwrap();
    let missing = shown("shop.a@3", &folder);

    let written: Value = serde_json::from_str(&effect("shop.a", "10", &"d".repeat(130))).unwrap();
    assert_eq!(tenth.manifest.map(Value::Object), Some(written));
    assert!(
        tenth.digest.to_string().starts_with("sha256:") && tenth.digest.to_string().len() == 71
    );
    assert_eq!(tenth.from, KindFrom::Lock);
    assert_eq!(
        missing,
        Err(ProgramRefusal::NoKind(NoKind {
            kind: "shop.a@3".to_owned()
        }))
    );
}

/// What the leaves of `kinds` take is judged as each word is read: a kind with its version, a `--limit` from 1 to 100, and a folder that is not empty.
///
/// Scenario: the words `shop`, `shop.a@`, `0`, `101`, `1e2`, an empty word and `shop.a@1` are judged as the kind of `kinds show`, `--after` and `--limit` of `kinds list`, and the folder of `kinds lock`.
///
/// Expected behavior:
/// - `shop.a@1` is taken as a kind, and `shop`, `shop.a@` refused as one, saying that it is written `name@version`;
/// - `1` and `100` are taken as a limit, and `0`, `101` and `1e2` refused;
/// - an empty folder is refused.
#[test]
fn the_words_of_the_kinds_leaves_are_judged_by_their_forms() {
    assert_eq!(
        Leaf::KindsShow.judged("kind", "shop.a@1").ok(),
        Some(json!("shop.a@1"))
    );
    for word in ["shop", "shop.a@"] {
        let refused = Leaf::KindsShow.judged("kind", word).unwrap_err();
        assert!(refused.0.contains("`name@version`"), "{word}");
        assert!(Leaf::KindsList.judged("after", word).is_err(), "{word}");
    }
    for (word, taken) in [
        ("1", Some(json!(1))),
        ("100", Some(json!(100))),
        ("0", None),
        ("101", None),
        ("1e2", None),
    ] {
        assert_eq!(Leaf::KindsList.judged("limit", word).ok(), taken, "{word}");
    }
    assert!(Leaf::KindsLock.judged("folder", "").is_err());
}

/// `check` and the leaves of `kinds` read a folder's lock file alike, by one reading: one that stands and is not text refuses each with the same refusal, and one that is not there is none to each.
///
/// Scenario: a folder holds a document that names no kind, and a folder named `kinds.lock.json`; `check` and `kinds list` each read the folder; then the folder named so is removed, and each reads it again.
///
/// Expected behavior:
/// - each is first refused as `file_unreadable` of a folder, with the lock file's path as the system resolves it, alike;
/// - then `check` checked one document, and `kinds list` holds no item.
#[test]
fn check_and_the_kinds_leaves_read_a_lock_file_alike() {
    let folder = folder("alike");
    crate::aids::written(&folder, "a.workflow.json", crate::aids::plain("a"));
    fs::create_dir(folder.join("kinds.lock.json")).unwrap();

    let path = crate::kinds::resolved(&folder.join("kinds.lock.json"));
    let checked = crate::aids::checked(&[&folder], &folder);
    let listing = listed(Some(&folder), &json!({}), &folder);
    fs::remove_dir(folder.join("kinds.lock.json")).unwrap();
    let checked_again = crate::aids::checked(&[&folder], &folder);
    let listed_again = listed(Some(&folder), &json!({}), &folder).unwrap();

    let refusal = ProgramRefusal::FileUnreadable(output::FileUnreadable::Folder { path });
    assert_eq!(checked, Err(refusal.clone()));
    assert_eq!(listing, Err(refusal));
    assert_eq!(
        checked_again,
        Ok(output::Checked {
            documents: std::num::NonZeroU32::new(1).unwrap()
        })
    );
    assert_eq!(listed_again.count(), 0);
}
