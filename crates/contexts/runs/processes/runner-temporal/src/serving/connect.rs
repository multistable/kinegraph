// SPDX-License-Identifier: Apache-2.0
//! How the serving connects to Temporal by itself: one try after another, each reading the files of the CA and of the API key where they are named, the waits between them growing on the server's clock.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use runner::Clock;
use temporalio_client::errors::{ClientConnectError, ClientNewError};
use temporalio_client::{Client, ClientOptions, Connection, ConnectionOptions, TlsOptions, Url};

use runs::ServerTemporal;

/// The wait after the first try that fails, which doubles after each try that fails up to [`MOST_APART`]: a try is a connection and one call, so a Temporal that is back is reached within a second of the next wait's end.
pub(crate) const FIRST_TRY_AGAIN: Duration = Duration::from_secs(1);

/// The longest wait between two tries: a Temporal that comes back is reached within a minute of it, and a server whose Temporal stays away says so once a minute.
pub(crate) const MOST_APART: Duration = Duration::from_mins(1);

/// The longest that one try takes to open its connection, so that a try against an address that answers nothing ends.
const TRY_LIMIT: Duration = Duration::from_secs(10);

/// Returns a client of Temporal, once a try connects: each try that fails is said at `warn`, since a later try may mend it, with what it met, and is followed by a wait on `clock` as [`tried_again_after`] grows it.
pub(super) async fn connected(
    temporal: &ServerTemporal,
    target: &Url,
    clock: &impl Clock,
) -> Client {
    let mut wait = FIRST_TRY_AGAIN;
    loop {
        match tried(temporal, target).await {
            Ok(client) => return client,
            Err(met) => {
                log::warn!(
                    "Temporal is not reached: {met}; it is tried again in {} s",
                    wait.as_secs()
                );
                clock.until(clock.now().later_by(wait)).await;
                wait = tried_again_after(wait);
            }
        }
    }
}

/// What a try that fails met, said in the serving's line in fixed words: none names a file's contents, a path or an address that the settings give, or a text that the system or Temporal's library gave (security §4).
#[derive(Debug)]
enum Met {
    /// `whose` file, which the settings name, cannot be read.
    Unread { whose: &'static str },
    /// The API key's file holds no text once the line's end that closes it is taken off: no key is handed over.
    NoText,
    /// The API key holds a byte that no request's header may hold: no key is handed over, since Temporal's library would ask with none.
    NoHeader,
    /// Temporal was not reached.
    NotReached,
    /// Temporal's library made no client of the Temporal namespace. It fails so only by a plugin of its feature `experimental`, which this build leaves off; the library's type of the error is no empty one that a match could leave out.
    NotMade,
}

impl fmt::Display for Met {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread { whose } => write!(formatter, "{whose} file cannot be read"),
            Self::NoText => formatter.write_str("the API key's file holds no text"),
            Self::NoHeader => {
                formatter.write_str("the API key is no text that a request's header may hold")
            }
            Self::NotReached => formatter.write_str("no connection was made"),
            Self::NotMade => formatter.write_str("Temporal's library made no client"),
        }
    }
}

/// Returns the wait before the try after one that followed a wait of `wait`: twice as long, and at most [`MOST_APART`].
fn tried_again_after(wait: Duration) -> Duration {
    wait.saturating_mul(2).min(MOST_APART)
}

/// Tries once: reads the files that `temporal` names, connects to `target` with them and returns a client of `temporal`'s Temporal namespace, or what it met, which names no file's contents.
async fn tried(temporal: &ServerTemporal, target: &Url) -> Result<Client, Met> {
    let mut options = ConnectionOptions::new(target.clone())
        .connect_timeout(TRY_LIMIT)
        .build();
    if let Some(tls) = &temporal.tls {
        let ca = match tls.ca.as_deref() {
            Some(path) => Some(read(path, "the CA's")?),
            None => None,
        };
        let key = match tls.api_key_file.as_deref() {
            Some(path) => Some(keyed(&read(path, "the API key's")?)?),
            None => None,
        };
        options.tls_options = Some(TlsOptions::builder().maybe_server_root_ca_cert(ca).build());
        options.api_key = key;
    }
    let connection = Connection::connect(options)
        .await
        .map_err(|_: ClientConnectError| Met::NotReached)?;
    let options = ClientOptions::new(temporal.namespace.clone()).build();
    Client::new(connection, options).map_err(|_: ClientNewError| Met::NotMade)
}

/// Returns the bytes of the file at `path`, or what its reading met, naming it as `whose` file.
fn read(path: &Path, whose: &'static str) -> Result<Vec<u8>, Met> {
    std::fs::read(path).map_err(|_| Met::Unread { whose })
}

/// Returns the API key that the file's bytes, `bytes`, hold: the bytes with every `\n` and `\r` at their end taken off, and nothing else. Where none is left, it is [`Met::NoText`]; where one of them is no byte that `http`'s `HeaderValue::from_str` takes into a header, a visible ASCII character (`0x21` to `0x7E`), a space or a tab, it is [`Met::NoHeader`]. Each byte left is a character of ASCII, and the key is their text.
fn keyed(bytes: &[u8]) -> Result<String, Met> {
    let mut key = bytes;
    while let [rest @ .., b'\n' | b'\r'] = key {
        key = rest;
    }
    if key.is_empty() {
        return Err(Met::NoText);
    }
    if !key.iter().all(|byte| matches!(byte, b' '..=b'~' | b'\t')) {
        return Err(Met::NoHeader);
    }
    Ok(key.iter().copied().map(char::from).collect())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::future::{Future, pending, ready};
    use std::pin::pin;
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use futures_util::future::{Either, select};
    use runner::Clock;
    use runs::{Instant, ServerTemporal};
    use temporalio_client::Url;
    use tokio::sync::Notify;

    use super::{Met, connected, keyed, read, tried_again_after};

    /// The longest that the test of the tries runs.
    const LIMIT: Duration = Duration::from_secs(30);

    /// How many waits the test of the tries takes.
    const WAITS: usize = 5;

    /// A clock that stands at one instant, and records the instant of each wait, which ends at once, until it has [`WAITS`] of them; a later wait never ends.
    struct Recorded {
        /// The instant at which it stands.
        now: Instant,
        /// The instant of each wait, in the order asked.
        asked: Mutex<Vec<Instant>>,
        /// Told once it has [`WAITS`] of them.
        full: Notify,
    }

    impl Clock for Recorded {
        fn now(&self) -> Instant {
            self.now
        }

        fn until(&self, at: Instant) -> impl Future<Output = ()> + Send {
            let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
            if asked.len() < WAITS {
                asked.push(at);
                if asked.len() == WAITS {
                    self.full.notify_one();
                }
                Either::Left(ready(()))
            } else {
                Either::Right(pending())
            }
        }
    }

    /// Each wait between two tries doubles, from a second, and stops at a minute.
    ///
    /// Scenario: the wait after each wait of 1, 2, 4, 8, 16, 32 and 60 seconds.
    ///
    /// Expected behavior:
    /// - 2, 4, 8, 16, 32, 60 and 60 seconds.
    #[test]
    fn each_wait_between_tries_doubles_from_one_second_up_to_a_minute() {
        let waits = [1, 2, 4, 8, 16, 32, 60]
            .map(|wait| tried_again_after(Duration::from_secs(wait)).as_secs());
        assert_eq!(waits, [2, 4, 8, 16, 32, 60, 60]);
    }

    /// The serving waits on the server's clock between two tries that fail, 1 second after the first and twice as long after each next.
    ///
    /// Scenario: on one thread, the serving tries to connect to an address of `127.0.0.1` at which nothing listens, with no TLS, on a clock that stands at one instant and ends each wait at once, until five waits were asked.
    ///
    /// Expected behavior:
    /// - the five waits end 1, 2, 4, 8 and 16 seconds after the clock's instant.
    ///
    /// It breaks where the first wait is a minute, where a wait does not double, and where the tries wait on tokio's sleep in place of the clock: the clock then records no wait, and the test does not end within its limit.
    #[test]
    fn the_tries_wait_on_the_server_s_clock_one_second_doubling() {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|listener| listener.local_addr())
            .unwrap()
            .port();
        let temporal = ServerTemporal {
            address: format!("127.0.0.1:{port}"),
            namespace: "default".to_owned(),
            tls: None,
            queue: "kinegraph".to_owned(),
            queues: BTreeMap::new(),
        };
        let target = Url::parse(&format!("http://{}", temporal.address)).unwrap();
        let now: Instant = "2026-12-26T09:30:00Z".parse().unwrap();
        let clock = Recorded {
            now,
            asked: Mutex::new(Vec::new()),
            full: Notify::new(),
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let trying = pin!(connected(&temporal, &target, &clock));
            let full = pin!(clock.full.notified());
            tokio::time::timeout(LIMIT, select(trying, full))
                .await
                .unwrap();
        });
        let asked = clock.asked.into_inner().unwrap();
        let expected = [1, 2, 4, 8, 16].map(|seconds| now.later_by(Duration::from_secs(seconds)));
        assert_eq!(asked, expected);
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
}
