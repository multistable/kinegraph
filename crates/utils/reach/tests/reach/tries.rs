// SPDX-License-Identifier: Apache-2.0
//! The tries to reach Temporal (Temporal runner §1): the waits between them, the API key as its file holds it, and the words of a try that failed.

use std::time::Duration;

use kinegraph_reach::temporal::{Met, keyed, read, tried_again_after};

/// Each wait between two tries doubles, from a second, and stops at a minute.
///
/// Scenario: the wait after each wait of 1, 2, 4, 8, 16, 32 and 60 seconds.
///
/// Expected behavior:
/// - 2, 4, 8, 16, 32, 60 and 60 seconds.
#[test]
fn each_wait_between_tries_doubles_from_one_second_up_to_a_minute() {
    let waits =
        [1, 2, 4, 8, 16, 32, 60].map(|wait| tried_again_after(Duration::from_secs(wait)).as_secs());
    assert_eq!(waits, [2, 4, 8, 16, 32, 60, 60]);
}

/// An API key's file that holds nothing but the line's ends that close it holds no key, and none is handed over.
///
/// Scenario: the key read from a file of no byte, of `\n`, and of `\r\n\n`, and from one of `key\r\n`.
///
/// Expected behavior:
/// - the first three are no text;
/// - the last is the key `key`.
///
/// It breaks where a key that is empty once its line's ends are taken off is handed over.
#[test]
fn a_key_s_file_that_holds_no_text_hands_no_key_over() {
    for bytes in [&b""[..], b"\n", b"\r\n\n"] {
        assert!(matches!(keyed(bytes), Err(Met::NoText)), "{bytes:?}");
    }
    assert_eq!(keyed(b"key\r\n").ok().as_deref(), Some("key"));
}

/// An API key that holds a byte that no request's header may hold is refused before it is handed over.
///
/// Scenario: the key read from a file that opens with UTF-8's byte-order mark, from one whose key holds a second line, and from one whose key holds the byte 127.
///
/// Expected behavior:
/// - each is a key that no header may hold.
///
/// It breaks where such a key is handed over, which Temporal's library would drop, asking with no key.
#[test]
fn a_key_that_no_header_may_hold_is_refused() {
    for bytes in [&b"\xEF\xBB\xBFkey\n"[..], b"key\nmore\n", b"key\x7F"] {
        assert!(matches!(keyed(bytes), Err(Met::NoHeader)), "{bytes:?}");
    }
}

/// An API key that holds a space and a tab, which a request's header may hold, is handed over as it is.
///
/// Scenario: the key read from a file of `a b\tc\r\n`.
///
/// Expected behavior:
/// - a key with a space and a tab is handed over as it is, `a b\tc`.
///
/// It breaks where the key may hold no space or tab.
#[test]
fn a_key_that_holds_a_space_and_a_tab_is_handed_over_as_it_is() {
    assert_eq!(keyed(b"a b\tc\r\n").ok().as_deref(), Some("a b\tc"));
}

/// A file that the settings name and that cannot be read is said by whose file it is alone: neither its path nor the system's words stand in the sentence.
///
/// Scenario: the CA's file is named at `ca.pem` in a folder that is not there, so that the system's words are "No such file or directory".
///
/// Expected behavior:
/// - the try meets the CA's file unread, and says "the CA's file cannot be read", and nothing more.
///
/// It breaks where the sentence holds the path or the system's words.
#[test]
fn a_file_that_cannot_be_read_is_said_without_its_path_or_the_system_s_words() {
    let path = std::env::temp_dir().join("kinegraph-no-such-folder/ca.pem");

    let met = read(&path, "the CA's").err().map(|met| met.to_string());

    assert_eq!(met.as_deref(), Some("the CA's file cannot be read"));
}

/// Each failure that a try meets is said in a fixed sentence of its own, whole.
///
/// Scenario: what a try met is said of a key's file with no text, of a key that no header may hold, of a Temporal that is not reached, and of a client that Temporal's library did not make.
///
/// Expected behavior:
/// - "the API key's file holds no text";
/// - "the API key is no text that a request's header may hold";
/// - "no connection was made";
/// - "Temporal's library made no client".
#[test]
fn each_failure_that_a_try_meets_is_said_in_its_fixed_sentence() {
    let said =
        [Met::NoText, Met::NoHeader, Met::NotReached, Met::NotMade].map(|met| met.to_string());

    assert_eq!(
        said,
        [
            "the API key's file holds no text",
            "the API key is no text that a request's header may hold",
            "no connection was made",
            "Temporal's library made no client",
        ]
    );
}
