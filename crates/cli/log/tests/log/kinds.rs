// SPDX-License-Identifier: Apache-2.0
//! The kind of an error that the system gave, said as a word of a closed set (security §4).

use std::collections::BTreeSet;
use std::io::{self, ErrorKind};

use kinegraph_cli_log::{KINDS, OTHER, kind_of};

/// Each kind that the set names is said by its word, any other as `other`, and never by the system's own text.
///
/// Scenario: an error is made of each kind that the set names, and of `Other`, `QuotaExceeded` and `FileTooLarge`, each with the text `planted mark`.
///
/// Expected behavior:
/// - each kind of the set is said by its word, and the three others as `other`;
/// - no word holds the text;
/// - the words are distinct, and each is written in lower case with underscores.
#[test]
fn each_kind_is_said_by_its_word_and_any_other_as_other() {
    for (kind, word) in KINDS {
        assert_eq!(
            kind_of(&io::Error::new(kind, "planted mark")),
            word,
            "{kind:?}"
        );
    }
    for kind in [
        ErrorKind::Other,
        ErrorKind::QuotaExceeded,
        ErrorKind::FileTooLarge,
    ] {
        assert_eq!(
            kind_of(&io::Error::new(kind, "planted mark")),
            OTHER,
            "{kind:?}"
        );
    }

    let words: BTreeSet<&str> = KINDS.iter().map(|(_, word)| *word).chain([OTHER]).collect();
    assert_eq!(words.len(), KINDS.len() + 1);
    for word in words {
        assert!(!word.contains("planted"), "{word}");
        assert!(
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
            "{word}"
        );
    }
}
