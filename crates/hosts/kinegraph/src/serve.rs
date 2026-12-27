// SPDX-License-Identifier: Apache-2.0
//! The server: it takes its store, listens, says where, goes on from its store with the runs that it holds, and serves until a signal stops it, saying that it is there after each 15 seconds in which nothing else was written (command line §1).
//!
//! It takes its store before it listens, as a server serves it as it starts (versions §3), so that a store that it does not serve is said before any call is taken. It holds the store first, then reads it (command line §5, "Why a store is refused"): it refuses a store that the other runner has served, as runs' tables say before the store is opened with the server's settings, and then, in development, makes and moves a store that is older or not there, and in production makes and moves nothing; then it writes its runner into a store that names none, and refuses the store where another server wrote the other runner there meanwhile (local §1). A store that it refuses as it holds it, or at its first reading of the version, holds what it held, its version, its tables and their rows, and stays in the journal that it was in; one that a development server moves and then refuses keeps each move that was made, since `forward` of `crates/utils/sqlite` commits each move by itself. Held, that a refused move leaves the moves before it, by `a_move_that_sqlite_refuses_is_made_not_at_all` of `crates/utils/sqlite`.
//!
//! It starts in two steps, so that `ready`, which says where it listens, is written only once it does, and once it has taken the signals that stop it: a stop that is sent on `ready` is not lost. `SIGINT`, which is what Ctrl-C sends, stops it at once, unless it drains already. `SIGTERM` drains it: `/readyz` fails first, while it serves on.
//!
//! It goes on with runs through the local runner (local §1): one [`LocalRunner`] and its task, spawned on the server's runtime as it starts, which goes on with each live run of the store (local §6), over runs' tables and releases' in the store, each through a connection of its own, a map of checked graphs, the waiters of a held `read`, and the server's clock, read from the system's time. The routes are handed the same tables, map, waiters and clock, and a clone of the runner, so that what a call writes is what the runner goes on from, and what a step makes wakes the call that waits for it; and one count of the requests held open, [`HELD`] at once. Once nothing is served, the runner is dropped, and the task with the runtime, at a point where the task gives the thread back. That point is always between two of its writes, each one transaction that the store keeps whole or not at all (local §3), so a server that starts next goes on from the store (local §6). A server takes no sole use of its store, so nothing refuses a second server over the same file, and each would go on with its runs.
//!
//! The two steps and the race of the signals are those of the program of <https://github.com/multistable/munus> at 8c0eb0e6115935a207ba2dc3b6b13d6971b142ca.

use std::fmt;
use std::future::{Future, poll_fn};
use std::io::{self, ErrorKind};
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use listen::{Bounds, Holds, Phases, Stop};
use output::{ListenRefused, ListenWhy, ProgramRefusal, Readied, ServeReady, StoreRefused};
use runner_local::{LocalRunner, Task};
use runs::ServerRunner;
use runs_clock::SystemClock;
use runs_sqlite::Whose;
use settings::{Runner, Settings};
use starting::{CHECKED_GRAPHS, CheckedGraphs, Waiters};
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio::time::{Instant, MissedTickBehavior, interval_at};

use crate::describe;
use crate::migrate::MOVES;
use crate::route::{Routes, gate};
use crate::space::Served;

/// The bounds that the server holds its callers to, each chosen so:
///
/// - `head`, 16 KiB: twice the least that the listener takes. A browser sends 1 or 2 KiB, and the rest is room for what a proxy on the way adds.
/// - `head_time`, 10 s: a head takes milliseconds. A browser also opens connections ahead of need and sends nothing on them, and this is what frees their slots.
/// - `body`, 16 MiB: the most that any call takes, `deploy`'s, and what is read off a refused request, or off one of a route that takes no body, so that its caller reads the answer, and not a reset, whatever route its request named. Each call's own bound stays its `Call`'s (API §1): 2 MiB, and 16 MiB for `deploy`.
/// - `body_time`, 10 s: as for a head. It covers `deploy`'s 16 MiB too, so a caller that sends that much sends it within 10 s.
/// - `connections`, 128 beside the [`HELD`] requests held open: each call takes one, and a page needs three or four, so the requests held open take none of the 128 on which a server answers at once (API §6). The listener counts them as one number, whatever each connection does, so where fewer than `HELD` are held open it answers on more than 128 at once, where API §6 has a connection past those 128 wait. Where the system lets the server open fewer files than that, as macOS's default of 256 does, an `accept` past that limit is refused, and the listener rests for 100 ms and accepts again.
/// - `drain_time`, 10 s: as long as a head may take, so that a caller taken at the last moment has the time that any other has.
pub(crate) const BOUNDS: Bounds = Bounds {
    head: 16_384,
    head_time: Duration::from_secs(10),
    body: release_calls::DEPLOYMENT_BODY,
    body_time: Duration::from_secs(10),
    connections: 128 + HELD,
    drain_time: Duration::from_secs(10),
};

/// How many requests the server holds open at once, held requests of `read` and `take` together: API §6's bound, settings §2's default of `held`.
pub(crate) const HELD: usize = 500;

/// How long a server stopped by `SIGTERM` serves on while `/readyz` fails, so that whoever sends it calls learns to stop. With the bound on a drain's time, a stop ends within 15 s, half of what Kubernetes gives by default.
const SERVING_ON: Duration = Duration::from_secs(5);

/// How long a server writes nothing before it writes `heartbeat` (command line §1).
const HEARTBEAT: Duration = Duration::from_secs(15);

/// A server that listens, and serves once it is asked to.
pub(crate) struct Listening {
    /// The runtime that it runs on, of one thread: an answer that reads the store, and each thing that the runner's task does, which reads and writes the store, run on it, and each waits there no longer than the store's busy time, `store::BUSY`; every other answer is in memory already.
    ///
    /// The one thread is what lets the adapters serve the `memory` store: one database in memory that each context's connection shares (`sqlite::SharedMemory`), which keeps no write-ahead log. Each call of an adapter runs its transaction to its end before the thread goes on, so on one thread no two transactions overlap, and no read waits on a write.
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
    /// The runner, whose task goes on with the runs of the store while one of its runners is held, and is dropped with the runtime where it gives the thread back, between two of its writes.
    runner: LocalRunner,
}

/// What the server keeps in its store: each context's tables, through a connection of its own to the one database.
pub(crate) struct Kept {
    /// releases' tables.
    pub(crate) releases: releases_sqlite::Tables,
    /// runs' tables.
    pub(crate) runs: runs_sqlite::Tables,
}

/// Why a server does not listen.
#[derive(Debug)]
pub(crate) enum Unserved {
    /// `listen_refused`: another program listens on the address, the system does not permit it, or no interface of this machine has it (command line §5).
    Listen(ProgramRefusal),
    /// A failure that no reason of the command line names.
    Failed(Failed),
}

/// A failure of a server to listen or to run that no reason of the command line names: it is said on standard error alone.
#[derive(Debug)]
pub(crate) enum Failed {
    /// The system refuses the address for a cause that `listen_refused` does not name.
    Refused(SocketAddr, io::Error),
    /// The system does not give what a server runs on.
    Unrun(io::Error),
}

/// Returns why a server does not run, where the system did not give it what it runs on and answered `error`.
const fn unrun(error: io::Error) -> Unserved {
    Unserved::Failed(Failed::Unrun(error))
}

impl fmt::Display for Failed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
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
        return Unserved::Failed(Failed::Refused(address, error));
    };
    Unserved::Listen(ProgramRefusal::ListenRefused(ListenRefused {
        listen: address.to_string(),
        why,
    }))
}

/// Returns releases' tables and runs' in the store that `settings` name, which a server in their mode serves as it starts (versions §3), held and then read as `store::served` holds and reads it: held, the store is refused where runs' tables say that the other runner has served it, or, naming none, that it keeps a run, which the local runner alone wrote (local §1, temporal §1), through a connection that is given its busy time alone, before it is opened with its settings or moved; read, it is reached, and made and moved where it is older or not there and the server is in development. Then runs' tables are opened through a further connection to it, over which the server writes its runner where the store names none, and finds whether another server wrote the other runner there meanwhile.
///
/// # Errors
///
/// The program's refusal of the store's reason, made from what [`store::served`] or [`store::Opened::further`] gives, or [`store::Opened::refusal`] of what SQLite met as the runner was written; and `store_refused` with `other_runner` where the store is the other runner's.
pub(crate) fn store(settings: &Settings) -> Result<Kept, ProgramRefusal> {
    let runner = server_runner(settings);
    let holding = |unsettled: &mut _| match runs_sqlite::runner_read(unsettled, runner)? {
        Some(Whose::Other) => Ok(Some(StoreRefused::OtherRunner)),
        Some(Whose::This) | None => Ok(None),
    };
    let opened = store::served(
        settings.store(),
        MOVES,
        settings.mode(),
        store::BUSY,
        holding,
    )
    .map_err(ProgramRefusal::from)?;
    let runs = runs_sqlite::Tables::new(opened.further().map_err(ProgramRefusal::from)?);
    match runs.runner_written(runner) {
        Ok(Whose::This) => {}
        Ok(Whose::Other) => {
            return Err(ProgramRefusal::StoreRefused(StoreRefused::OtherRunner));
        }
        Err(fault) => return Err(ProgramRefusal::from(opened.refusal(fault))),
    }
    Ok(Kept {
        releases: releases_sqlite::Tables::new(opened.connection),
        runs,
    })
}

/// Returns the runner that `settings` name, by its word.
const fn server_runner(settings: &Settings) -> ServerRunner {
    match settings.runner() {
        Runner::Local => ServerRunner::Local,
        Runner::Temporal(_) => ServerRunner::Temporal,
    }
}

/// The runner's task over runs' tables and releases' in the store, the map of checked graphs and the server's clock.
pub(crate) type Going = Task<runs_sqlite::Tables, releases_sqlite::Tables, SystemClock>;

/// Returns what the calls in a space are answered over `store`, with `held` requests held open at once, and the runner's task, which goes on with the runs of `store` over the same tables, map of checked graphs, waiters and clock once it is spawned.
pub(crate) fn served(store: Kept, held: usize) -> (Served, Going) {
    let releases = Arc::new(store.releases);
    let runs = Arc::new(store.runs);
    let graphs = Arc::new(CheckedGraphs::new(CHECKED_GRAPHS));
    let waiters = Arc::new(Waiters::default());
    let clock = Arc::new(SystemClock);
    let (runner, task) = LocalRunner::new(
        Arc::clone(&runs),
        Arc::clone(&releases),
        Arc::clone(&graphs),
        Arc::clone(&waiters),
        Arc::clone(&clock),
    );
    let served = Served {
        releases,
        runs,
        graphs,
        waiters,
        clock,
        runner,
        holds: Holds::new(held),
    };
    (served, task)
}

impl Listening {
    /// Listens where `settings` say, with the routes that read from `store`, takes the signals that stop the server, and spawns the runner's task over `store` on its runtime.
    ///
    /// # Errors
    ///
    /// [`Unserved`] where it does not come to listen.
    pub(crate) fn start(settings: &Settings, store: Kept) -> Result<Self, Unserved> {
        let address = settings.listen();
        let phases = Phases::new();
        let described = describe::body().map_err(|error| unrun(error.into()))?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(unrun)?;
        let listener = runtime
            .block_on(TcpListener::bind(address))
            .map_err(|error| unlistened(address, error))?;
        let address = listener.local_addr().map_err(unrun)?;
        let (served, task) = served(store, HELD);
        let runner = served.runner.clone();
        let routes = Routes::new(described, phases.clone(), gate(settings, address), served);
        let signals = {
            let _entered = runtime.enter();
            let interrupt = signal(SignalKind::interrupt()).map_err(unrun)?;
            let terminate = signal(SignalKind::terminate()).map_err(unrun)?;
            (interrupt, terminate)
        };
        runtime.spawn(task.go_on());
        Ok(Self {
            runtime,
            listener,
            address,
            signals,
            routes,
            phases,
            runner,
        })
    }

    /// Returns what `ready` says of the server: where it listens.
    pub(crate) fn readied(&self) -> Readied {
        Readied::Serve(ServeReady {
            url: format!("http://{}", self.address),
        })
    }

    /// Serves until `SIGINT` or `SIGTERM`, calling `beat` after each [`HEARTBEAT`] in which it did not, and returns once it holds no connection, with the runner dropped and its task with the runtime, as the module's head says.
    pub(crate) fn serve(self, beat: impl FnMut()) {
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
        let routes = Arc::new(self.routes);
        let served = listen::run(self.listener, routes, BOUNDS, self.phases, stop);
        self.runtime.block_on(beating(served, HEARTBEAT, beat));
        drop(self.runner);
    }
}

/// Awaits `served`, calling `beat` after each `period` in which it did not, and none once `served` has ended.
async fn beating(served: impl Future<Output = ()>, period: Duration, mut beat: impl FnMut()) {
    let mut served = pin!(served);
    let mut beats = interval_at(Instant::now() + period, period);
    beats.set_missed_tick_behavior(MissedTickBehavior::Delay);
    poll_fn(|context| {
        if served.as_mut().poll(context).is_ready() {
            return Poll::Ready(());
        }
        while beats.poll_tick(context).is_ready() {
            beat();
        }
        Poll::Pending
    })
    .await;
}

#[cfg(test)]
mod tests {
    use std::io::{self, ErrorKind};
    use std::net::{Ipv4Addr, SocketAddr};
    use std::time::Duration;

    use output::{ListenRefused, ListenWhy, ProgramRefusal};
    use tokio::time::{Instant, sleep};

    use super::{Failed, HEARTBEAT, Unserved, beating, unlistened};

    /// A server beats after each 15 seconds in which it did not, and not once what it serves has ended (command line §1).
    ///
    /// Scenario: on a stopped clock, what is served ends after 40 seconds, and the server beats with its period.
    ///
    /// Expected behavior:
    /// - it beats twice, after 15 seconds and after 30, and not before 15;
    /// - it returns after 40 seconds, and beats no more.
    #[test]
    fn a_server_beats_after_each_15_seconds_until_what_it_serves_ends() {
        let stopped = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap();

        let (beats, ended) = stopped.block_on(async {
            let started = Instant::now();
            let mut beats = Vec::new();
            let served = sleep(Duration::from_secs(40));
            beating(served, HEARTBEAT, || beats.push(started.elapsed())).await;
            (beats, started.elapsed())
        });

        let seconds = Duration::from_secs;
        assert_eq!(beats, [seconds(15), seconds(30)]);
        assert_eq!(ended, seconds(40));
    }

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
            Unserved::Failed(Failed::Refused(refused, error)) => Err((refused, error.kind())),
            Unserved::Listen(_) | Unserved::Failed(Failed::Unrun(_)) => {
                Err((address, ErrorKind::Unsupported))
            }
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
