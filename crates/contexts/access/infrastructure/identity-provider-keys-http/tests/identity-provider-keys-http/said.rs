// SPDX-License-Identifier: Apache-2.0
//! What the adapter says in the log where keys cannot be read: once as that begins, and nothing that a credential or a reply holds.

use std::sync::{Mutex, PoisonError};

use kinegraph_principals::Proof;
use log::{Level, LevelFilter, Log, Metadata, Record};

use crate::arranged::{Arranged, Moved, gives, proved, signed};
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
    log::set_logger(&KEPT).unwrap();
    log::set_max_level(LevelFilter::Trace);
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

    let lines = KEPT.0.lock().unwrap_or_else(PoisonError::into_inner);
    let said: Vec<_> = (lines.iter())
        .filter(|(_, line)| line.contains("`said`"))
        .cloned()
        .collect();
    let cannot = "the keys of the identity provider `said` cannot be read";
    assert_eq!(
        said,
        [
            format!("{cannot}: the reply has status 503, and not 200"),
            format!("{cannot}: what came is no set of keys"),
        ]
        .map(|line| (Level::Warn, line))
    );
}
