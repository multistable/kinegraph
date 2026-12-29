// SPDX-License-Identifier: Apache-2.0
//! How a worker reaches Temporal: its tries, its waits and what it says, each the twin of the test of its name in `python/kinegraph/tests/sdk/temporal/test_connect.py`. What Temporal is reached through is stood in for, on a clock that moves to the end of each wait at once. What one try of Temporal's library is handed, and its limit, `library`'s tests hold, and what a stop does, `serving`'s.

use std::cell::RefCell;
use std::fs::{remove_file, write};
use std::future::ready;
use std::path::PathBuf;
use std::time::Duration;

use log::Level;
use reach::temporal::Met;
use tokio::time::Instant;

use super::{Handed, Reaches, reached};
use crate::Tls;
use crate::given::{folder, ran, said};

/// What one try is handed, and when on the clock it is made.
type Try = (Option<Handed>, Duration);

/// What stands in for Temporal's library: its tries meet that Temporal is not reached, as many times as `fails` says, and then connect. It keeps each try, and does `between` after each.
struct Stood {
    /// How many tries do not reach Temporal.
    fails: usize,
    /// When the test starts.
    from: Instant,
    /// Each try.
    tries: RefCell<Vec<Try>>,
}

impl Stood {
    /// Returns one whose first `fails` tries do not reach Temporal.
    fn failing(fails: usize) -> Self {
        Self {
            fails,
            from: Instant::now(),
            tries: RefCell::default(),
        }
    }
}

impl Reaches for Stood {
    /// How many tries it took.
    type Client = usize;

    fn tried(&self, handed: Option<Handed>) -> impl Future<Output = Result<usize, Met>> {
        let mut tries = self.tries.borrow_mut();
        tries.push((handed, self.from.elapsed()));
        ready(if tries.len() > self.fails {
            Ok(tries.len())
        } else {
            Err(Met::NotReached)
        })
    }
}

/// The worker waits 1 second after the first try that fails, and twice as long after each next, up to a minute.
///
/// Scenario: Temporal is not reached eight times, and then is, with no TLS told.
///
/// Expected behavior:
/// - the eight waits are 1, 2, 4, 8, 16, 32, 60 and 60 seconds;
/// - each try is handed nothing of TLS;
/// - the worker is given the client of the ninth.
#[test]
fn the_tries_wait_one_second_doubling() {
    let (client, tries) = ran(async {
        let stood = Stood::failing(8);
        (reached(&stood, None).await, stood.tries.into_inner())
    });

    assert_eq!(client, 9);
    assert!(tries.iter().all(|(handed, _)| handed.is_none()));
    let waits: Vec<u64> = (tries.windows(2))
        .map(|pair| pair[1].1.saturating_sub(pair[0].1).as_secs())
        .collect();
    assert_eq!(waits, [1, 2, 4, 8, 16, 32, 60, 60]);
}

/// A try that has not reached Temporal is said at warning, in fixed words (security §4).
///
/// Scenario: Temporal is not reached twice, and then is.
///
/// Expected behavior:
/// - the worker says each at warning, with when it tries again;
/// - it says nothing of the third.
#[test]
fn a_try_that_does_not_reach_temporal_is_said_in_fixed_words() {
    said();

    ran(async { reached(&Stood::failing(2), None).await });

    let words = "Temporal is not reached: no connection was made; it is tried again in";
    assert_eq!(
        said(),
        [
            (Level::Warn, format!("{words} 1 s")),
            (Level::Warn, format!("{words} 2 s")),
        ]
    );
}

/// What changes the two files between two tries: the files, and the number of the try that comes next.
fn changed(ca: &PathBuf, key: &PathBuf, next: usize) {
    match next {
        2 => {
            write(ca, "second").unwrap();
            write(key, "second-key\n").unwrap();
        }
        3 => remove_file(ca).unwrap(),
        4 => {
            write(ca, "last").unwrap();
            remove_file(key).unwrap();
        }
        5 => write(key, "\n").unwrap(),
        6 => write(key, "\u{feff}key").unwrap(),
        7 => write(key, "last-key").unwrap(),
        _ => panic!("the seventh try connects"),
    }
}

/// Each try reads the two files again, and hands over what it read then (worker §5).
///
/// Scenario: the first try hands over the certificates and the key, and fails; the files are changed before the second, which fails; the file of certificates is gone at the third, and the file of the API key at the fourth, where the other is back; the key's file holds a line ending alone at the fifth, and a byte-order mark at the sixth; at the seventh both are whole.
///
/// Expected behavior:
/// - Temporal is tried three times: with what the files held first, with what they held once changed, and with what they hold last;
/// - each try between says which file it could not use, and why, and nothing is connected.
#[test]
fn each_try_reads_the_files_again() {
    let folder = folder("each-try");
    let (ca, key) = (folder.join("ca.pem"), folder.join("key"));
    write(&ca, "first").unwrap();
    write(&key, "first-key\n").unwrap();
    let tls = Tls {
        ca: Some(ca.clone()),
        api_key_file: Some(key.clone()),
    };
    said();

    let tries = ran(async {
        let stood = Stood::failing(2);
        // Each change is made half a second before the next try's wait of 1, 2, 4, 8, 16 and 32 seconds ends.
        let changing = async {
            for next in 2..=7 {
                let before = Duration::from_secs((1 << (next - 1)) - 1);
                tokio::time::sleep_until(stood.from + before - Duration::from_millis(500)).await;
                changed(&ca, &key, next);
            }
        };
        futures_util::future::join(reached(&stood, Some(&tls)), changing).await;
        stood.tries.into_inner()
    });

    let handed = |ca: &str, key: &str| {
        Some(Handed {
            ca: Some(ca.as_bytes().to_vec()),
            api_key: Some(key.to_owned()),
        })
    };
    let connected: Vec<_> = tries.into_iter().map(|(handed, _)| handed).collect();
    assert_eq!(
        connected,
        [
            handed("first", "first-key"),
            handed("second", "second-key"),
            handed("last", "last-key"),
        ]
    );
    let met: Vec<String> = (said().into_iter())
        .filter_map(|(_, line)| line.split_once("; ").map(|(met, _)| met.to_owned()))
        .collect();
    assert_eq!(
        met,
        [
            "Temporal is not reached: no connection was made",
            "Temporal is not reached: no connection was made",
            "Temporal is not reached: the CA's file cannot be read",
            "Temporal is not reached: the API key's file cannot be read",
            "Temporal is not reached: the API key's file holds no text",
            "Temporal is not reached: the API key is no text that a request's header may hold",
        ]
    );
}

/// With TLS on and no file of certificates, Temporal is verified by this machine's own.
///
/// Scenario: the file of the API key alone is told, with TLS on, and the first try connects; and then neither file is.
///
/// Expected behavior:
/// - the try is handed TLS with no certificates, and the key, or none.
#[test]
fn tls_with_a_key_and_no_file_of_certificates_is_the_system_s() {
    let key = folder("system-s").join("key");
    write(&key, "the-key\n").unwrap();
    for (told, api_key) in [(Some(key), Some("the-key".to_owned())), (None, None)] {
        let tries = ran(async {
            let stood = Stood::failing(0);
            let tls = Tls {
                ca: None,
                api_key_file: told,
            };
            reached(&stood, Some(&tls)).await;
            stood.tries.into_inner()
        });

        assert_eq!(tries.len(), 1);
        assert_eq!(tries[0].0, Some(Handed { ca: None, api_key }));
    }
}
