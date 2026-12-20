// SPDX-License-Identifier: Apache-2.0
//! The server: it listens, says where, and serves until a signal stops it.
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
use settings::Settings;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::signal::unix::{Signal, SignalKind, signal};

use crate::describe;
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
    /// The runtime that it runs on, of one thread: every answer is in memory already.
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
    /// Another program listens on the address.
    Taken(SocketAddr),
    /// The system refuses the address otherwise.
    Refused(SocketAddr, io::Error),
    /// The system does not give what a server runs on.
    Unrun(io::Error),
}

impl fmt::Display for Unserved {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Taken(address) => write!(
                formatter,
                "another program listens on {address}: stop it, or give another address with `--listen <address>:<port>`"
            ),
            Self::Refused(address, error) => write!(
                formatter,
                "cannot listen on {address}: {error}: give another address with `--listen <address>:<port>`"
            ),
            Self::Unrun(error) => write!(formatter, "cannot run a server: {error}"),
        }
    }
}

impl Listening {
    /// Listens where `settings` say, and takes the signals that stop the server.
    ///
    /// # Errors
    ///
    /// [`Unserved`] where it does not come to listen.
    pub(crate) fn start(settings: &Settings) -> Result<Self, Unserved> {
        let address = settings.listen();
        let phases = Phases::new();
        let described = describe::line().map_err(|error| Unserved::Unrun(error.into()))?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(Unserved::Unrun)?;
        let listener = runtime
            .block_on(TcpListener::bind(address))
            .map_err(|error| {
                if error.kind() == ErrorKind::AddrInUse {
                    Unserved::Taken(address)
                } else {
                    Unserved::Refused(address, error)
                }
            })?;
        let address = listener.local_addr().map_err(Unserved::Unrun)?;
        let routes = Routes::new(described, phases.clone(), gate(settings, address.port()));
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
