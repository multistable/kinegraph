// SPDX-License-Identifier: Apache-2.0
//! How a program that has not reached Temporal tries again, as the Temporal runner does (Temporal runner §1): the waits between two tries, the longest that one takes to connect, the reading of the files that a try hands over, and what a try that failed met, in fixed words.
//!
//! Nothing of Temporal's library stands here: whoever names the library makes the try itself, waits on a clock of its own, and says the words in its own log.

use std::fmt;
use std::path::Path;
use std::time::Duration;

/// The wait after the first try that fails, which doubles after each try that fails up to [`MOST_APART`]: a Temporal that is back is reached within a second of the next wait's end.
pub const FIRST_TRY_AGAIN: Duration = Duration::from_secs(1);

/// The longest wait between two tries: a Temporal that comes back is reached within a minute of it, and a program whose Temporal stays away says so once a minute.
pub const MOST_APART: Duration = Duration::from_mins(1);

/// The longest that one try takes to connect, whole, so that a try against an address that answers nothing ends: whoever makes the try puts it around all of the connecting. Temporal's library is given it too, for the opening of its socket, which by itself does not bound TLS's opening; and the library's first call has a longer limit of its own.
pub const TRY_LIMIT: Duration = Duration::from_secs(10);

/// What a try that fails met, said in a program's line in fixed words: none names a file's contents, a path or an address that the program is told, or a text that the system or Temporal's library gave (security §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Met {
    /// `whose` file, which the program is told, cannot be read.
    Unread {
        /// Whose file it is, as the line names it, such as `the CA's`.
        whose: &'static str,
    },
    /// The API key's file holds no text once the line's end that closes it is taken off: no key is handed over.
    NoText,
    /// The API key holds a byte that no request's header may hold: no key is handed over, since Temporal's library would ask with none.
    NoHeader,
    /// Temporal was not reached.
    NotReached,
    /// Temporal's library made no client of the Temporal namespace.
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
#[must_use]
pub fn tried_again_after(wait: Duration) -> Duration {
    wait.saturating_mul(2).min(MOST_APART)
}

/// Returns the bytes of the file at `path`, `whose` file it is, such as `the CA's`.
///
/// # Errors
///
/// [`Met::Unread`] where the file cannot be read, with `whose` alone.
pub fn read(path: &Path, whose: &'static str) -> Result<Vec<u8>, Met> {
    std::fs::read(path).map_err(|_| Met::Unread { whose })
}

/// Returns the API key that the file's bytes, `bytes`, hold: the bytes with every `\n` and `\r` at their end taken off, and nothing else. Each byte left is a character of ASCII, and the key is their text.
///
/// # Errors
///
/// [`Met::NoText`] where none is left, and [`Met::NoHeader`] where one of them is no byte that a request's header may hold: a visible ASCII character (`0x21` to `0x7E`), a space or a tab.
pub fn keyed(bytes: &[u8]) -> Result<String, Met> {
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
