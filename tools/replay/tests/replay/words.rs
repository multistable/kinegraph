// SPDX-License-Identifier: Apache-2.0
//! What the program's words ask for: a run whose words ask for nothing that it does, or name a folder that is not there or cannot be judged, judges nothing and says why.

use crate::folder::{Folder, run};

/// Words that ask for nothing, a folder that is not there, a base or files that git cannot give, a list or a recorded list that cannot be read, and a file that cannot be written are not judged.
///
/// Scenario: beside a folder that the program can judge, it runs with no word, with an unknown command, with a word too many, and over a folder that is not there; then it checks a folder whose repository has no `origin/main`, one whose `origin/main` shares no history with `HEAD`, one whose repository's index is no index, one whose `closed.toml` is a folder, and one whose `lists/capabilities.jsonl` is; then it writes a folder whose `passed.txt` is a folder, and one whose `parity.toml` is.
///
/// Expected behavior:
/// - the folder itself is judged, and the run exits 0;
/// - each other run exits 2 and prints no finding;
/// - each says on standard error why it judged nothing: the words ask for nothing that it does; the command is no command of it; the folder is not there; what the lists held at the base is not known, as git said it, or because the two share no history; the files that the repository holds are not known, as git said it; `closed.toml` could not be read; `lists/capabilities.jsonl` could not be read; `passed.txt` could not be written; `parity.toml` could not be written.
#[test]
fn what_cannot_be_judged_is_not_judged() {
    let folder = Folder::new("what_cannot_be_judged_is_not_judged");
    let root = folder.root();
    let absent = folder.path("nothing-here");
    let unknown = Folder::new("what_cannot_be_judged_is_not_judged_without_a_base");
    unknown.git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    let apart = Folder::new("what_cannot_be_judged_is_not_judged_apart_from_its_base");
    let root_commit = apart.git(&["commit-tree", "HEAD^{tree}", "-m", "apart"]);
    apart.git(&["update-ref", "refs/remotes/origin/main", root_commit.trim()]);
    let unlisted = Folder::new("what_cannot_be_judged_is_not_judged_without_an_index");
    unlisted.write(".git/index", "no index");
    let unread = Folder::new("what_cannot_be_judged_is_not_judged_unread");
    unread.remove("closed.toml");
    unread.write("closed.toml/inside", "");
    let unrowed = Folder::new("what_cannot_be_judged_is_not_judged_unrowed");
    unrowed.write("lists/capabilities.jsonl/inside", "");
    let unwritable = Folder::new("what_cannot_be_judged_is_not_judged_unwritable");
    unwritable.remove("passed.txt");
    unwritable.write("passed.txt/inside", "");
    let untabled = Folder::new("what_cannot_be_judged_is_not_judged_untabled");
    untabled.lines(
        "lists/capabilities.jsonl",
        &[r#"{"row":"code","id":"1a2b3c4d5e","name":"brew.too_hot"}"#],
    );
    untabled.write("parity.toml/inside", "");
    let [
        unknown,
        apart,
        unlisted,
        unread,
        unrowed,
        unwritable,
        untabled,
    ] = [
        unknown, apart, unlisted, unread, unrowed, unwritable, untabled,
    ]
    .map(|each| each.root());
    let asked: [(&[&str], &str); 11] = [
        (&[], "the words ask for nothing that it does"),
        (&["judge", &root], "`judge` is no command of it"),
        (
            &["check", &root, "more"],
            "the words ask for nothing that it does",
        ),
        (&["check", &absent], "is not there"),
        (
            &["check", &unknown],
            "what the lists held at the base is not known: `git merge-base HEAD origin/main` failed: fatal: ",
        ),
        (
            &["check", &apart],
            "what the lists held at the base is not known: `git merge-base HEAD origin/main` failed: `HEAD` and `origin/main` share no history\n",
        ),
        (
            &["check", &unlisted],
            "the files that the repository holds are not known: `git ls-files -z --cached --others --exclude-standard` failed: ",
        ),
        (&["check", &unread], "/closed.toml` could not be read: "),
        (
            &["check", &unrowed],
            "/lists/capabilities.jsonl` could not be read: ",
        ),
        (
            &["write", &unwritable],
            "/passed.txt` could not be written: ",
        ),
        (
            &["write", &untabled],
            "/parity.toml` could not be written: ",
        ),
    ];
    assert_eq!(folder.check().exit, Some(0));
    for (words, says) in asked {
        let said = run(words);

        assert_eq!(said.exit, Some(2), "{words:?}");
        assert_eq!(said.out, "", "{words:?}");
        assert!(said.err.starts_with("replay: "), "{words:?}: {}", said.err);
        assert!(said.err.contains(says), "{words:?}: {}", said.err);
    }
}
