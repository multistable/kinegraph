// SPDX-License-Identifier: Apache-2.0
//! The keys of one identity provider, kept: when they are read, how long they count, and the one read that every call which needs one shares (principals §2.1).
//!
//! The instants are the host's clock's, and each is counted from the beginning of a read, so a key counts for no longer than the page says. Where that clock is set back, an instant that it has yet to reach again is taken for the present one: keys are then kept no longer than from that moment on.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use exchange::{NotGot, Peer, Place, Replied, Unreplied};
use principals::Prefix;
use tokio::sync::watch;

use crate::Clock;
use crate::keys::Keys;

/// How long keys are used before a credential has them read again.
const FRESH: Duration = Duration::from_mins(5);

/// The least time between two reads.
const BETWEEN: Duration = Duration::from_mins(1);

/// How long keys count that cannot be read again.
const LONGEST: Duration = Duration::from_hours(1);

/// The longest that a read takes.
const LIMIT: Duration = Duration::from_secs(5);

/// The most bytes of a document of keys.
const LONGEST_BYTES: usize = 64 * 1024;

/// An identity provider's keys, as they are kept.
#[derive(Debug)]
pub(crate) struct Kept {
    /// The identity provider, which a line of the log names so.
    prefix: Prefix,
    /// The path and the query of its keys.
    path: String,
    /// The server that gives them.
    peer: Peer,
    /// What is held, and what is being read. No one waits for the network with it in hand.
    state: Mutex<State>,
}

/// What is held of an identity provider, and what is being read.
#[derive(Debug, Default)]
struct State {
    /// The keys of the last read that gave some, and when it began.
    held: Option<(Arc<Keys>, SystemTime)>,
    /// When the last read began.
    tried: Option<SystemTime>,
    /// What ends as the last read does: a read is in flight while its other end is there.
    reading: Option<watch::Receiver<()>>,
    /// Whether the last read gave no keys, which the log says as it begins.
    failing: bool,
}

/// Why a read gave no keys, which the log says in words that hold nothing of what came.
#[derive(Debug)]
enum Unread {
    /// No whole reply came within [`LIMIT`].
    Late,
    /// The reply is longer than [`LONGEST_BYTES`].
    TooLong,
    /// The reply has this status, and not 200.
    Status(u16),
    /// What came is no set of keys.
    NoSet,
    /// No reply came.
    Unreplied(Unreplied),
}

impl fmt::Display for Unread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Late => formatter.write_str("no whole reply came within 5 seconds"),
            Self::TooLong => formatter.write_str("the reply is longer than 64 KiB"),
            Self::Status(status) => write!(formatter, "the reply has status {status}, and not 200"),
            Self::NoSet => formatter.write_str("what came is no set of keys"),
            Self::Unreplied(Unreplied::Unverified) => {
                formatter.write_str("the server's certificate, or its name, is not verified")
            }
            Self::Unreplied(Unreplied::NotHttp) => {
                formatter.write_str("what came is not an HTTP reply")
            }
            // What the connection says is the system's own text, which no line of the log holds.
            Self::Unreplied(Unreplied::Connection(_)) => {
                formatter.write_str("no connection was made, or it closed before the whole reply")
            }
        }
    }
}

/// What a call does for the keys that it needs.
enum Need {
    /// It has them, or has why there are none.
    Met(Option<Arc<Keys>>),
    /// It waits for the read in flight.
    Wait(watch::Receiver<()>),
}

impl Kept {
    /// Returns the keys of the identity provider `prefix` at `place`, of which none is read.
    pub(crate) fn new(prefix: Prefix, place: &Place) -> Self {
        Self {
            prefix,
            path: place.path().to_owned(),
            // No variable names certificates here: the machine's verify the server, as the
            // process's own environment may say which those are.
            peer: Peer::new(place.address().clone(), &HashMap::new()),
            state: Mutex::default(),
        }
    }

    /// Returns the keys that count for a credential whose key is `kid`, or none where none can be read: those that are held, where they are fresh and hold it; or else those that count once a read of them ended, which this begins or shares, but for one within a minute of the last.
    pub(crate) async fn keys(self: &Arc<Self>, kid: &str, clock: &Clock) -> Option<Arc<Keys>> {
        match self.need(kid, clock) {
            Need::Met(keys) => keys,
            Need::Wait(mut reading) => {
                // Nothing is ever sent: the wait ends as the read does, and drops its end.
                let _ended = reading.changed().await;
                self.state().counting(clock())
            }
        }
    }

    /// Returns what a call that needs `kid` does for its keys, and begins the read that it waits for where none is in flight.
    fn need(self: &Arc<Self>, kid: &str, clock: &Clock) -> Need {
        let mut state = self.state();
        let now = clock();
        if let Some(keys) = state.within(FRESH, now).filter(|keys| keys.hold(kid)) {
            return Need::Met(Some(keys));
        }
        // A read whose other end is gone ended, however it did.
        let in_flight = state
            .reading
            .as_ref()
            .filter(|read| read.has_changed().is_ok());
        if let Some(reading) = in_flight {
            return Need::Wait(reading.clone());
        }
        if state.tried.is_some_and(|tried| age(tried, now) < BETWEEN) {
            return Need::Met(state.counting(now));
        }
        let (ends, reading) = watch::channel(());
        state.tried = Some(now);
        state.reading = Some(reading.clone());
        drop(state);
        let kept = Arc::clone(self);
        // The read is no caller's: one that leaves ends it for no other.
        tokio::spawn(async move {
            kept.read(now).await;
            drop(ends);
        });
        Need::Wait(reading)
    }

    /// Reads the keys once, which began at `began`, and keeps what it gives; where it gives none, what was held is held on, and the log says so unless the read before gave none either.
    async fn read(&self, began: SystemTime) {
        let got = self.peer.got(&self.path, LONGEST_BYTES);
        let read = match tokio::time::timeout(LIMIT, got).await {
            Ok(got) => document(got),
            Err(_) => Err(Unread::Late),
        };
        let mut state = self.state();
        match read {
            Ok(keys) => {
                state.held = Some((Arc::new(keys), began));
                state.failing = false;
            }
            Err(why) => {
                let failed = std::mem::replace(&mut state.failing, true);
                drop(state);
                if !failed {
                    log::warn!(
                        "the keys of the identity provider `{}` cannot be read: {why}",
                        self.prefix
                    );
                }
            }
        }
    }

    /// Returns the state, whoever held it last.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl State {
    /// Returns the keys that are held, where they count at `now`.
    fn counting(&mut self, now: SystemTime) -> Option<Arc<Keys>> {
        self.within(LONGEST, now)
    }

    /// Returns the keys that are held, where at `now` they are younger than `longest`; and takes each instant that the clock has yet to reach again for `now`.
    fn within(&mut self, longest: Duration, now: SystemTime) -> Option<Arc<Keys>> {
        self.tried = self.tried.map(|tried| tried.min(now));
        let (keys, read) = self.held.as_mut()?;
        *read = (*read).min(now);
        (age(*read, now) < longest).then(|| Arc::clone(keys))
    }
}

/// Returns how long before `now` the instant `since` was, which is no later.
fn age(since: SystemTime, now: SystemTime) -> Duration {
    now.duration_since(since).unwrap_or_default()
}

/// Returns the keys that a reply gives, or why it gives none.
fn document(got: Result<Replied, NotGot>) -> Result<Keys, Unread> {
    match got {
        Ok(Replied {
            status: 200,
            retry_after_seconds: _,
            body,
        }) => Keys::read(&body).ok_or(Unread::NoSet),
        Ok(Replied {
            status,
            retry_after_seconds: _,
            body: _,
        }) => Err(Unread::Status(status)),
        Err(NotGot::TooLong) => Err(Unread::TooLong),
        Err(NotGot::Unreplied(why)) => Err(Unread::Unreplied(why)),
    }
}

#[cfg(test)]
mod tests {
    use exchange::Unreplied;

    use super::Unread;

    /// That an identity provider's server is not verified is said in words of its own. It stands here, since the crate's other tests have no server over TLS, whose certificate could be refused.
    ///
    /// Scenario: the reason is written, as the log's line ends with it.
    ///
    /// Expected behavior:
    /// - it says that the certificate, or the name, is not verified.
    #[test]
    fn a_server_that_is_not_verified_is_said_to_be_so() {
        assert_eq!(
            Unread::Unreplied(Unreplied::Unverified).to_string(),
            "the server's certificate, or its name, is not verified"
        );
    }
}
