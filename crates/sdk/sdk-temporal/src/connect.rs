// SPDX-License-Identifier: Apache-2.0
//! How a worker for the Temporal runner reaches Temporal: one try after another, until one does, as a server of the Temporal runner tries (Temporal runner §1, worker §5).
//!
//! Each try reads the file of certificates and the file of the API key again, where they are told, and hands over what it read then: a file that cannot be read, or a file of the API key that holds no key that a request can carry, is a try that has not reached Temporal, and nothing is connected. What each try reads, the waits and the words of one that failed are `reach`'s ([`reach::temporal`]).

use reach::temporal::{FIRST_TRY_AGAIN, Met, keyed, read, tried_again_after};

use crate::Tls;

/// What a try hands Temporal's library of the files that the worker is told, as they stand when it starts.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Handed {
    /// The certificates against which Temporal's is verified, or none where the machine's own verify it.
    pub(crate) ca: Option<Vec<u8>>,
    /// The API key.
    pub(crate) api_key: Option<String>,
}

/// What a worker tries to reach Temporal through.
pub(crate) trait Reaches {
    /// A client of Temporal.
    type Client;

    /// Tries once to connect, over TLS with what `handed` holds where it is some, and returns a client, or what the try met.
    fn tried(&self, handed: Option<Handed>) -> impl Future<Output = Result<Self::Client, Met>>;
}

/// Returns a client of Temporal's once a try through `temporal` connects, however many that takes: each try that fails is said at `warn`, since a later one may mend it, with what it met, and is followed by a wait as [`tried_again_after`] grows it.
pub(crate) async fn reached<T: Reaches>(temporal: &T, tls: Option<&Tls>) -> T::Client {
    let mut wait = FIRST_TRY_AGAIN;
    loop {
        let met = match tls.map(handed).transpose() {
            Ok(handed) => match temporal.tried(handed).await {
                Ok(client) => return client,
                Err(met) => met,
            },
            Err(met) => met,
        };
        log::warn!(
            "Temporal is not reached: {met}; it is tried again in {} s",
            wait.as_secs()
        );
        tokio::time::sleep(wait).await;
        wait = tried_again_after(wait);
    }
}

/// Returns what the files of `tls` hold.
///
/// # Errors
///
/// [`Met`] where one cannot be read, or the API key's holds no key that a request can carry.
fn handed(tls: &Tls) -> Result<Handed, Met> {
    let ca = tls.ca().map(|path| read(path, "the CA's"));
    let key = tls.api_key_file().map(|path| read(path, "the API key's"));
    Ok(Handed {
        ca: ca.transpose()?,
        api_key: key.transpose()?.map(|held| keyed(&held)).transpose()?,
    })
}

#[cfg(test)]
mod tests;
