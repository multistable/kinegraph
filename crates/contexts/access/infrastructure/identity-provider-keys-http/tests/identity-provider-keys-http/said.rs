// SPDX-License-Identifier: Apache-2.0
//! What the adapter says in the log where keys cannot be read: once as that begins, in fixed words, and nothing that a credential, a reply or the system says.

use std::net::TcpListener;
use std::sync::{Mutex, Once, PoisonError};

use kinegraph_principals::{Proof, Signed};
use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::arranged::{Arranged, Moved, gives, proved, signed, stopped};
use crate::giving::{Giving, reply};
use crate::signing::Signing;

/// The logger that keeps each line said, with its level.
struct Kept(Mutex<Vec<(Level, String)>>);

/// The one logger of the program.
static KEPT: Kept = Kept(Mutex::new(Vec::new()));

impl Log for Kept {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &Record<'_>) {
        let mut lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        lines.push((record.level(), record.args().to_string()));
    }

    fn flush(&self) {}
}

/// Sets the logger, once.
static SET: Once = Once::new();

/// Keeps every line said from here on, where they are not kept already.
fn listen() {
    SET.call_once(|| {
        log::set_logger(&KEPT).unwrap();
        log::set_max_level(LevelFilter::Trace);
    });
}

/// Returns each line said of the identity provider `prefix`, with its level, in the order said.
fn said_of(prefix: &str) -> Vec<(Level, String)> {
    let lines = KEPT.0.lock().unwrap_or_else(PoisonError::into_inner);
    (lines.iter())
        .filter(|(_, line)| line.contains(&format!("`{prefix}`")))
        .cloned()
        .collect()
}

/// Returns the line, a warning, that says that the keys of the identity provider `prefix` cannot be read, and `why`.
fn unread(prefix: &str, why: &str) -> (Level, String) {
    let line = format!("the keys of the identity provider `{prefix}` cannot be read: {why}");
    (Level::Warn, line)
}

/// Returns what a key that the test makes signed for the identity provider `prefix`.
fn signed_for(prefix: &str) -> Signed {
    Signed {
        prefix: prefix.parse().unwrap(),
        ..signed(&Signing::new(), "a-kid")
    }
}

/// That keys cannot be read is said once as it begins, by the identity provider's prefix and why, and again only where it begins again.
///
/// Scenario: a server gives the keys of the identity provider `said` in this order: status 503, a text that is no set of keys, the keys, a text again, and status 404; what its key signed is asked once for each, a minute apart or as the keys are old, and three times more within each minute.
///
/// Expected behavior:
/// - what it signed has unread keys twice, and is then proved;
/// - the log holds two lines, each a warning: that the reply has status 503, and that what came is no set of keys;
/// - neither holds the `kid`, or what came.
#[test]
fn that_keys_cannot_be_read_is_said_once_as_it_begins() {
    listen();
    let key = Signing::new();
    let mut signed = signed(&key, "a-kid");
    signed.prefix = "said".parse().unwrap();
    let giving = Giving::replying(move |before| match before {
        0 => reply("503 Service Unavailable", &[], "what-came"),
        2 => gives(&[key.public("a-kid")]),
        4 => reply("404 Not Found", &[], "what-came"),
        _ => reply("200 OK", &[], "what-came"),
    });
    let arranged = Arranged::of(&[("said", giving.address(), "/")], Moved::new());

    for (seconds, expected) in [
        (0, Proof::Unread),
        (60, Proof::Unread),
        (120, proved(120)),
        (420, proved(420)),
        (480, proved(480)),
    ] {
        for _ in 0..4 {
            assert_eq!(arranged.at(seconds, &signed), expected);
        }
    }
    assert_eq!(giving.asked().len(), 5);

    assert_eq!(
        said_of("said"),
        [
            unread("said", "the reply has status 503, and not 200"),
            unread("said", "what came is no set of keys"),
        ]
    );
}

/// That an identity provider is not reached, or that its connection closes before the whole reply, is said in fixed words, and not in those that the system has for it.
///
/// Scenario: what a key signed is asked, once each, of an identity provider at a port where no one listens, of one whose server closes the connection with no reply, and of one whose server states 20 bytes and closes after 10.
///
/// Expected behavior:
/// - the keys of each cannot be read;
/// - the log holds one line of each, a warning, which whole is the identity provider's prefix and the same words, and so holds neither the address nor the number that the system gives the error.
#[test]
fn a_connection_that_fails_is_said_in_fixed_words() {
    listen();
    let free = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap()
    };
    let closing = Giving::replying(|_| Vec::new());
    let cut =
        Giving::replying(|_| b"HTTP/1.1 200 OK\r\ncontent-length: 20\r\n\r\n0123456789".to_vec());

    for (prefix, address) in [
        ("refusing", free),
        ("closing", closing.address()),
        ("cut", cut.address()),
    ] {
        let arranged = Arranged::of(&[(prefix, address, "/keys")], Moved::new());

        assert_eq!(arranged.at(0, &signed_for(prefix)), Proof::Unread);

        let why = "no connection was made, or it closed before the whole reply";
        assert_eq!(said_of(prefix), [unread(prefix, why)]);
    }
}

/// Each reason for which a reply gives no keys is said in words of its own: that it is none of HTTP's, that it is too long, and that it does not come.
///
/// Scenario: what a key signed is asked, once each, of an identity provider whose server answers in no HTTP, of one whose server gives a byte more than 64 KiB, and, with tokio's clock stopped, of one whose server takes connections and never answers.
///
/// Expected behavior:
/// - the keys of each cannot be read;
/// - the log holds one line of each, a warning, which whole is the identity provider's prefix and its own reason.
#[test]
fn a_reply_that_gives_no_keys_is_said_by_its_reason() {
    listen();
    let otherwise = Giving::replying(|_| b"no HTTP at all\r\n\r\n".to_vec());
    let long = Giving::replying(|_| reply("200 OK", &[], &" ".repeat(65_537)));
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let asking = |prefix, address| Arranged::of(&[(prefix, address, "/keys")], Moved::new());
    let waiting = Arranged {
        runtime: stopped(),
        ..asking("silent", silent.local_addr().unwrap())
    };

    for (prefix, arranged, why) in [
        (
            "otherwise",
            asking("otherwise", otherwise.address()),
            "what came is not an HTTP reply",
        ),
        (
            "long",
            asking("long", long.address()),
            "the reply is longer than 64 KiB",
        ),
        ("silent", waiting, "no whole reply came within 5 seconds"),
    ] {
        assert_eq!(arranged.at(0, &signed_for(prefix)), Proof::Unread);
        assert_eq!(said_of(prefix), [unread(prefix, why)]);
    }
}
