// SPDX-License-Identifier: Apache-2.0
//! The server: it takes its store, listens, says where, and serves until a signal stops it.
//!
//! It takes its store before it listens, as a server serves it as it starts (versions §3), so that a store that it does not serve is said before any call is taken: in development it makes and moves a store that is older or not there, and in production it makes and moves nothing; a store that it refuses is left as it was.
//!
//! It starts in two steps, so that the line that says where it listens is written only once it does, and once it has taken the signals that stop it: a stop that is sent on that line is not lost. `SIGINT`, which is what Ctrl-C sends, stops it at once, unless it drains already. `SIGTERM` drains it: `/readyz` fails first, while it serves on.
//!
//! The two steps and the race of the signals are those of the program of <https://github.com/multistable/munus> at 8c0eb0e6115935a207ba2dc3b6b13d6971b142ca.

use std::fmt;
use std::future::poll_fn;
use std::io::{self, ErrorKind};
use std::net::SocketAddr;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use listen::{Bounds, Phases, Stop};
use output::{ListenRefused, ListenWhy, ProgramRefusal};
use releases_sqlite::Tables;
use settings::Settings;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::signal::unix::{Signal, SignalKind, signal};

use crate::describe;
use crate::migrate::MOVES;
use crate::refused;
use crate::route::{Routes, gate};

/// The bounds that the server holds its callers to, each chosen so:
///
/// - `head`, 16 KiB: twice the least that the listener takes. A browser sends 1 or 2 KiB, and the rest is room for what a proxy on the way adds.
/// - `head_time`, 10 s: a head takes milliseconds. A browser also opens connections ahead of need and sends nothing on them, and this is what frees their slots.
/// - `body`, 2 MiB: the most that a call takes (API §1). This much is read off a refused call, or one of a route that takes no body, so that its caller reads the answer, and not a reset.
/// - `body_time`, 10 s: as for a head.
/// - `connections`, 128: each call takes one, and a page needs three or four. It stays below 256, the number of files that macOS lets a program open by default.
/// - `drain_time`, 10 s: as long as a head may take, so that a caller taken at the last moment has the time that any other has.
pub(crate) const BOUNDS: Bounds = Bounds {
    head: 16_384,
    head_time: Duration::from_secs(10),
    body: requests::BODY,
    body_time: Duration::from_secs(10),
    connections: 128,
    drain_time: Duration::from_secs(10),
};

/// How long a server stopped by `SIGTERM` serves on while `/readyz` fails, so that whoever sends it calls learns to stop. With the bound on a drain's time, a stop ends within 15 s, half of what Kubernetes gives by default.
const SERVING_ON: Duration = Duration::from_secs(5);

/// A server that listens, and serves once it is asked to.
pub(crate) struct Listening {
    /// The runtime that it runs on, of one thread: an answer that reads the store is read on it, and waits there no longer than the store's busy time, `store::BUSY`; every other answer is in memory already.
    runtime: Runtime,
    /// The listener.
    listener: TcpListener,
    /// The address that it listens on, its port the one that the system chose where it was asked for port 0.
    address: SocketAddr,
    /// The signals that stop it: `SIGINT`, and `SIGTERM`.
    signals: (Signal, Signal),
    /// What answers its calls.
    routes: Routes,
    /// Where it is in its run.
    phases: Phases,
}

/// Why a server does not listen.
#[derive(Debug)]
pub(crate) enum Unserved {
    /// `listen_refused`: another program listens on the address, the system does not permit it, or no interface of this machine has it (command line §5).
    Listen(ProgramRefusal),
    /// The system refuses the address for a cause that `listen_refused` does not name.
    Refused(SocketAddr, io::Error),
    /// The system does not give what a server runs on.
    Unrun(io::Error),
}

impl fmt::Display for Unserved {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Listen(refusal) => write!(formatter, "{}", refused::said(refusal)),
            Self::Refused(address, error) => write!(
                formatter,
                "cannot listen on {address}: {error}: give another address with `--listen <address>:<port>`"
            ),
            Self::Unrun(error) => write!(formatter, "cannot run a server: {error}"),
        }
    }
}

/// Returns why a server does not listen on `address`, where the system answered `error`: `listen_refused`, with the address as the settings give it and the word of its cause, for each of the three causes that the command line names (command line §5), and the system's refusal otherwise.
fn unlistened(address: SocketAddr, error: io::Error) -> Unserved {
    let causes = [
        (ErrorKind::AddrInUse, ListenWhy::InUse),
        (ErrorKind::PermissionDenied, ListenWhy::NotPermitted),
        (ErrorKind::AddrNotAvailable, ListenWhy::NotAssigned),
    ];
    let Some((_, why)) = (causes.into_iter()).find(|(kind, _)| *kind == error.kind()) else {
        return Unserved::Refused(address, error);
    };
    Unserved::Listen(ProgramRefusal::ListenRefused(ListenRefused {
        listen: address.to_string(),
        why,
    }))
}

/// Returns releases' tables in the store that `settings` name, which a server in their mode serves as it starts (versions §3): reached, and made and moved where it is older or not there and the server is in development.
///
/// # Errors
///
/// The program's refusal of the store's reason, made from what [`store::served`] gives.
pub(crate) fn store(settings: &Settings) -> Result<Tables, ProgramRefusal> {
    let opened = store::served(settings.store(), MOVES, settings.mode(), store::BUSY)
        .map_err(ProgramRefusal::from)?;
    Ok(Tables::new(opened.connection))
}

impl Listening {
    /// Listens where `settings` say, with the routes that read from `store`, and takes the signals that stop the server.
    ///
    /// # Errors
    ///
    /// [`Unserved`] where it does not come to listen.
    pub(crate) fn start(settings: &Settings, store: Tables) -> Result<Self, Unserved> {
        let address = settings.listen();
        let phases = Phases::new();
        let described = describe::body().map_err(|error| Unserved::Unrun(error.into()))?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(Unserved::Unrun)?;
        let listener = runtime
            .block_on(TcpListener::bind(address))
            .map_err(|error| unlistened(address, error))?;
        let address = listener.local_addr().map_err(Unserved::Unrun)?;
        let routes = Routes::new(described, phases.clone(), gate(settings, address), store);
        let signals = {
            let _entered = runtime.enter();
            let interrupt = signal(SignalKind::interrupt()).map_err(Unserved::Unrun)?;
            let terminate = signal(SignalKind::terminate()).map_err(Unserved::Unrun)?;
            (interrupt, terminate)
        };
        Ok(Self {
            runtime,
            listener,
            address,
            signals,
            routes,
            phases,
        })
    }

    /// Returns the line that says that the server listens, and where, with no line feed.
    pub(crate) fn ready(&self) -> serde_json::Value {
        serde_json::json!({ "event": "server.ready", "url": format!("http://{}", self.address) })
    }

    /// Serves until `SIGINT` or `SIGTERM`, and returns once it holds no connection.
    pub(crate) fn serve(self) {
        let (mut interrupt, mut terminate) = self.signals;
        let stop = poll_fn(|context| {
            if interrupt.poll_recv(context).is_ready() {
                Poll::Ready(Stop::Now)
            } else if terminate.poll_recv(context).is_ready() {
                Poll::Ready(Stop::Draining(SERVING_ON))
            } else {
                Poll::Pending
            }
        });
        self.runtime.block_on(listen::run(
            self.listener,
            Arc::new(self.routes),
            BOUNDS,
            self.phases,
            stop,
        ));
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind};
    use std::net::{Ipv4Addr, SocketAddr};

    use output::{ListenRefused, ListenWhy, ProgramRefusal};

    use super::{Unserved, unlistened};

    /// Each cause that the command line names of an address that a server cannot listen on is `listen_refused` with its word, and any other is the system's refusal (command line §5).
    ///
    /// Scenario: the system's refusal of `127.0.0.1:80` is each of `AddrInUse`, `PermissionDenied`, `AddrNotAvailable` and `Other`, made from its kind alone.
    ///
    /// Expected behavior:
    /// - the first three are `listen_refused` of `127.0.0.1:80`, with `in_use`, `not_permitted` and `not_assigned`;
    /// - `Other` is the system's refusal of that address, with its kind.
    #[test]
    fn each_cause_of_an_address_refused_is_its_word_and_any_other_the_system_s() {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 80));
        let said = |kind| match unlistened(address, io::Error::from(kind)) {
            Unserved::Listen(ProgramRefusal::ListenRefused(ListenRefused { listen, why })) => {
                Ok((listen, why))
            }
            Unserved::Refused(refused, error) => Err((refused, error.kind())),
            Unserved::Listen(_) | Unserved::Unrun(_) => Err((address, ErrorKind::Unsupported)),
        };

        let causes = [
            ErrorKind::AddrInUse,
            ErrorKind::PermissionDenied,
            ErrorKind::AddrNotAvailable,
            ErrorKind::Other,
        ]
        .map(said);

        let listen = address.to_string();
        assert_eq!(
            causes,
            [
                Ok((listen.clone(), ListenWhy::InUse)),
                Ok((listen.clone(), ListenWhy::NotPermitted)),
                Ok((listen, ListenWhy::NotAssigned)),
                Err((address, ErrorKind::Other)),
            ]
        );
    }
}
