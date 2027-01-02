// SPDX-License-Identifier: Apache-2.0
//! How the serving connects to Temporal by itself: one try after another, each reading the files of the CA and of the API key where they are named, the waits between them growing on the server's clock, and the limit of each try on tokio's, as the library's own is. What each try reads, how long it may take, the waits and the words of one that failed are `reach`'s ([`reach::temporal`]).

use std::error::Error;

use futures_util::future::join;
use reach::temporal::{
    FIRST_TRY_AGAIN, Met, TRY_LIMIT, keyed, read, tried_again_after, unconnected,
};
use runner::Clock;
use temporalio_client::errors::{ClientConnectError, ClientNewError};
use temporalio_client::{Client, ClientOptions, Connection, ConnectionOptions, TlsOptions, Url};
use tokio::net::lookup_host;
use tokio::time::error::Elapsed;
use tokio::time::timeout;

use runs::ServerTemporal;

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

/// Tries once: reads the files that `temporal` names, connects to `target` with them and returns a client of `temporal`'s Temporal namespace, or what it met, which names no file's contents.
async fn tried(temporal: &ServerTemporal, target: &Url) -> Result<Client, Met> {
    let mut options = ConnectionOptions::new(target.clone())
        .connect_timeout(TRY_LIMIT)
        .build();
    // A name may give an address that this machine has no way to. The library's balancing over a name's addresses, which is on unless it is told otherwise, would take that one at every try, since one that fails is the first to be ready; without it the addresses are tried in turn.
    options.dns_load_balancing = None;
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
    // The library says that a name is not found by a text alone, so the name is looked up here too: beside the connecting, which looks it up itself, so that a resolver that is slow to answer takes its time once.
    let connecting = join(lookup_host(&temporal.address), Connection::connect(options));
    // The try's own limit: what the library bounds by itself is less, as `TRY_LIMIT` says.
    let (found, connected) = timeout(TRY_LIMIT, connecting)
        .await
        .map_err(|_: Elapsed| Met::NotReached)?;
    let connection = connected.map_err(|error| {
        if found.is_err() {
            Met::NameNotFound
        } else {
            met(&error)
        }
    })?;
    let options = ClientOptions::new(temporal.namespace.clone()).build();
    // The library fails so only by a plugin of its feature `experimental`, which this build leaves off; its type of the error is no empty one that a match could leave out.
    Client::new(connection, options).map_err(|_: ClientNewError| Met::NotMade)
}

/// Returns what a try met whose connecting ended with `error`, its address's name found. The status of the library's first call is Temporal's answer only where nothing caused it and its metadata names gRPC's own type of content: of any other answer, as a proxy's page of HTML is, and of one that is cut, the library makes a status of its own.
fn met(error: &ClientConnectError) -> Met {
    let ClientConnectError::SystemInfoCallError(status) = error else {
        return unconnected(error);
    };
    let form = status.metadata().get("content-type");
    let grpc_s = form.is_some_and(|form| form.as_bytes().starts_with(b"application/grpc"));
    if grpc_s && status.source().is_none() {
        Met::Refused {
            code: format!("{:?}", status.code()),
        }
    } else {
        Met::NotReached
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::future::{Future, pending, ready};
    use std::pin::pin;
    use std::sync::{Mutex, PoisonError};
    use std::time::Duration;

    use futures_util::future::{Either, select};
    use reach::temporal::Met;
    use runner::Clock;
    use runs::{Instant, ServerTemporal, TemporalTls};
    use temporalio_client::Url;
    use tokio::net::TcpListener;
    use tokio::sync::Notify;

    use super::{connected, tried};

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

    /// Returns what a try met, over TLS where `tls` is some, at an address of this machine that takes its connection and answers nothing, or none where it had not ended within a minute; and the whole seconds that it took on tokio's clock, which stands still once the try's first bytes are there.
    fn unanswered(tls: Option<TemporalTls>) -> (Option<Met>, u64) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let listens = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let silent = async {
                let (taken, _) = listens.accept().await.unwrap();
                taken.readable().await.unwrap();
                tokio::time::pause();
                pending::<()>().await;
                drop(taken);
            };
            let scheme = if tls.is_some() { "https" } else { "http" };
            let temporal = ServerTemporal {
                address: listens.local_addr().unwrap().to_string(),
                namespace: "default".to_owned(),
                tls,
                queue: "kinegraph".to_owned(),
                queues: BTreeMap::new(),
            };
            let target = Url::parse(&format!("{scheme}://{}", temporal.address)).unwrap();
            let from = tokio::time::Instant::now();
            let trying = tokio::time::timeout(Duration::from_mins(1), tried(&temporal, &target));
            let Either::Right((met, _)) = select(pin!(silent), pin!(trying)).await else {
                panic!("the address never answers");
            };
            (met.ok().and_then(Result::err), from.elapsed().as_secs())
        })
    }

    /// A try that nothing answers is given up at the limit of a try, over TLS and over none (Temporal runner §1).
    ///
    /// Scenario: an address of this machine takes a connection and answers nothing, and a try of the serving's is made to it, over TLS with no CA and no key named, and another over no TLS; once the try's first bytes are there, so that its socket is connected, tokio's clock stands still, and moves to the next wait's end wherever nothing else is to be done.
    ///
    /// Expected behavior:
    /// - each try meets that Temporal is not reached, 10 seconds after its start, and not sooner or later.
    ///
    /// It breaks where Temporal's library alone bounds the connecting: the try over TLS then has not ended within a minute, and the one over no TLS ends only at the longer limit of the library's first call.
    #[test]
    fn a_try_that_is_not_answered_is_given_up_at_the_limit() {
        let no_file = TemporalTls {
            ca: None,
            api_key_file: None,
        };
        let ended = [Some(no_file), None].map(unanswered);
        let given_up = || (Some(Met::NotReached), 10);
        assert_eq!(ended, [given_up(), given_up()]);
    }
}
