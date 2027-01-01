// SPDX-License-Identifier: Apache-2.0
//! The tries to reach Temporal (Temporal runner §1): the waits between them, the API key as its file holds it, what a try met that made no connection, and the words of a try that failed.

use std::error::Error;
use std::fmt;
use std::io;
use std::time::Duration;

use kinegraph_reach::temporal::{Met, keyed, read, tried_again_after, unconnected};
use rustls::CertificateError::{NotValidForName, UnknownIssuer};
use rustls::Error::{HandshakeNotComplete, InvalidCertificate};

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
/// Scenario: what a try met is said of a key's file with no text, of a key that no header may hold, of a Temporal that answers that a call is not authenticated, of a certificate that is not verified, of a name that is not found, of a Temporal that is not reached, and of a client that Temporal's library did not make.
///
/// Expected behavior:
/// - "the API key's file holds no text";
/// - "the API key is no text that a request's header may hold";
/// - "Temporal answers Unauthenticated";
/// - "Temporal's certificate, or its name, is not verified";
/// - "its name is not found";
/// - "no connection was made";
/// - "Temporal's library made no client".
#[test]
fn each_failure_that_a_try_meets_is_said_in_its_fixed_sentence() {
    let code = "Unauthenticated".to_owned();
    let said = [
        Met::NoText,
        Met::NoHeader,
        Met::Refused { code },
        Met::Unverified,
        Met::NameNotFound,
        Met::NotReached,
        Met::NotMade,
    ]
    .map(|met| met.to_string());

    assert_eq!(
        said,
        [
            "the API key's file holds no text",
            "the API key is no text that a request's header may hold",
            "Temporal answers Unauthenticated",
            "Temporal's certificate, or its name, is not verified",
            "its name is not found",
            "no connection was made",
            "Temporal's library made no client",
        ]
    );
}

/// An error of a library's that another caused.
#[derive(Debug)]
struct Caused(Box<dyn Error>);

impl fmt::Display for Caused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("transport error")
    }
}

impl Error for Caused {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&*self.0)
    }
}

/// A try that made no connection is told by the type of what caused its failure, however many errors of a library's stand around it, and never by its words.
///
/// Scenario: what a try met is asked of a certificate of an issuer that is not known and of one that is not valid for the name, each as the system's error that rustls's stands in, alone and as what caused an error of a library's that caused another; then, as what caused one, of a handshake that is not complete, of a connection that the system refused, and of an error whose words are those of a certificate that is refused.
///
/// Expected behavior:
/// - each certificate is met as one that is not verified;
/// - each of the three others, that no connection was made.
#[test]
fn a_certificate_that_is_refused_is_told_by_the_type_of_its_error() {
    let caused = |error: io::Error| Caused(Box::new(Caused(Box::new(error))));
    for why in [UnknownIssuer, NotValidForName] {
        let refused =
            || io::Error::new(io::ErrorKind::InvalidData, InvalidCertificate(why.clone()));

        assert_eq!(unconnected(&refused()), Met::Unverified, "{why:?}");
        assert_eq!(unconnected(&caused(refused())), Met::Unverified, "{why:?}");
    }
    for error in [
        io::Error::new(io::ErrorKind::InvalidData, HandshakeNotComplete),
        io::Error::from(io::ErrorKind::ConnectionRefused),
        io::Error::other(InvalidCertificate(UnknownIssuer).to_string()),
    ] {
        let words = error.to_string();

        assert_eq!(unconnected(&caused(error)), Met::NotReached, "{words}");
    }
}
