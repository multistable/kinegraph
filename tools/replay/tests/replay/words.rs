// SPDX-License-Identifier: Apache-2.0
//! What the program's words ask for: a run whose words ask for nothing that it does, or name a folder that is not there, judges nothing and says why.

use crate::folder::{Folder, run};

/// Words that ask for nothing, and a folder that is not there, are not judged.
///
/// Scenario: beside a folder that the program can judge, it runs with no word, with an unknown command, with a word too many, and over a folder that is not there.
///
/// Expected behavior:
/// - the folder itself is judged, and the run exits 0;
/// - each run exits 2 and prints no finding;
/// - each says on standard error why it judged nothing: the words ask for nothing that it does; the command is no command of it; the folder is not there.
#[test]
fn what_cannot_be_judged_is_not_judged() {
    let folder = Folder::new("what_cannot_be_judged_is_not_judged");
    let root = folder.root();
    let absent = folder.path("nothing-here");
    let asked: [(&[&str], &str); 4] = [
        (&[], "the words ask for nothing that it does"),
        (&["judge", &root], "`judge` is no command of it"),
        (
            &["check", &root, "more"],
            "the words ask for nothing that it does",
        ),
        (&["check", &absent], "is not there"),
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
