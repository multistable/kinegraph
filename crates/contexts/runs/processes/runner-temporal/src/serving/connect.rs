// SPDX-License-Identifier: Apache-2.0
//! How the serving connects to Temporal by itself: one try after another, each reading the files of the CA and of the API key where they are named, the waits between them growing on the server's clock.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use runner::Clock;
use temporalio_client::errors::{ClientConnectError, ClientNewError};
use temporalio_client::{Client, ClientOptions, Connection, ConnectionOptions, TlsOptions, Url};

use super::Reached;

/// The wait after the first try that fails, which doubles after each try that fails up to [`MOST_APART`]: a try is a connection and one call, so a Temporal that is back is reached within a second of the next wait's end.
pub(crate) const FIRST_TRY_AGAIN: Duration = Duration::from_secs(1);

/// The longest wait between two tries: a Temporal that comes back is reached within a minute of it, and a server whose Temporal stays away says so once a minute.
pub(crate) const MOST_APART: Duration = Duration::from_mins(1);

/// The longest that one try takes to open its connection, so that a try against an address that answers nothing ends.
const TRY_LIMIT: Duration = Duration::from_secs(10);

/// Returns a client of Temporal, once a try connects: each try that fails is said at `warn`, since a later try may mend it, with what it met, and is followed by a wait on `clock` as [`tried_again_after`] grows it.
pub(super) async fn connected(reached: &Reached, target: &Url, clock: &impl Clock) -> Client {
    let mut wait = FIRST_TRY_AGAIN;
    loop {
        match tried(reached, target).await {
            Ok(client) => return client,
            Err(met) => {
                log::warn!(
                    "Temporal is not reached at {}: {met}; it is tried again in {} s",
                    reached.address,
                    wait.as_secs()
                );
                clock.until(clock.now().later_by(wait)).await;
                wait = tried_again_after(wait);
            }
        }
    }
}

/// What a try that fails met, said in the serving's line; none names a file's contents.
#[derive(Debug)]
enum Met {
    /// The file at `path`, `whose` file, cannot be read.
    Unread {
        whose: &'static str,
        path: PathBuf,
        error: std::io::Error,
    },
    /// The API key's file holds no text.
    NoText,
    /// The API key is no text that a request's header may hold.
    NoHeader,
    /// Temporal was not reached.
    NotReached(ClientConnectError),
    /// Temporal was reached, and no client of the namespace was made.
    NotMade(ClientNewError),
}

impl fmt::Display for Met {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread { whose, path, error } => {
                write!(
                    formatter,
                    "{whose} file {} cannot be read: {error}",
                    path.display()
                )
            }
            Self::NoText => formatter.write_str("the API key's file holds no text"),
            Self::NoHeader => {
                formatter.write_str("the API key is no text that a request's header may hold")
            }
            Self::NotReached(error) => write!(formatter, "{error}"),
            Self::NotMade(error) => write!(formatter, "{error}"),
        }
    }
}

/// Returns the wait before the try after one that followed a wait of `wait`: twice as long, and at most [`MOST_APART`].
fn tried_again_after(wait: Duration) -> Duration {
    wait.saturating_mul(2).min(MOST_APART)
}

/// Tries once: reads the files that `reached` names, connects to `target` with them and returns a client of `reached`'s namespace, or what it met, which names no file's contents.
async fn tried(reached: &Reached, target: &Url) -> Result<Client, Met> {
    let mut options = ConnectionOptions::new(target.clone())
        .connect_timeout(TRY_LIMIT)
        .build();
    if let Some(tls) = &reached.tls {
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
    let connection = Connection::connect(options).await.map_err(|error| {
        if matches!(error, ClientConnectError::InvalidHeaders(_)) {
            Met::NoHeader
        } else {
            Met::NotReached(error)
        }
    })?;
    Client::new(
        connection,
        ClientOptions::new(reached.namespace.clone()).build(),
    )
    .map_err(Met::NotMade)
}

/// Returns the bytes of the file at `path`, or what its reading met, naming it as `whose` file.
fn read(path: &Path, whose: &'static str) -> Result<Vec<u8>, Met> {
    std::fs::read(path).map_err(|error| Met::Unread {
        whose,
        path: path.to_owned(),
        error,
    })
}

/// Returns the API key that the file's bytes, `bytes`, hold: their text, with the line's end that closes it taken off, or what they met.
fn keyed(bytes: &[u8]) -> Result<String, Met> {
    let text = std::str::from_utf8(bytes).map_err(|_| Met::NoText)?;
    Ok(text.trim_end_matches(['\n', '\r']).to_owned())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::tried_again_after;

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
}
