// SPDX-License-Identifier: Apache-2.0
//! The process of Temporal's development server that a test starts, naming no type of Temporal's: the pinned `temporal`, alone, in memory, on a port of `127.0.0.1`, with time skipped where an execution asks for it, stopped with the test. The runner's tests reach it through `server.rs`, beside it, with a client of Temporal's; a suite that may name no library of Temporal's includes this file by its path, and finds the server ready once a connection to its port is made while its process runs.

use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::channel;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The pinned `temporal`, as `cargo xtask doctor --install` puts it in `target/tools`, beside the folder of the tests' own.
const TEMPORAL: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/../tools/bin/temporal");

/// The longest that a development server takes before it answers.
pub(crate) const READY: Duration = Duration::from_secs(30);

/// How long a test waits between two tries at a server that does not answer yet.
pub(crate) const TRIED_AGAIN: Duration = Duration::from_millis(100);

/// How many development servers a test starts, one after another, before it fails for none that answered.
pub(crate) const STARTS: usize = 3;

/// The namespace that the development server makes: the one where the tests' programs run.
pub(crate) const NAMESPACE: &str = "default";

/// Returns a port of `127.0.0.1` that is free as it is chosen.
pub(crate) fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// The process of a development server of Temporal's, started for one test and stopped once it is dropped.
pub(crate) struct DevProcess {
    /// Its process.
    child: Mutex<Child>,
    /// The port of its front end.
    port: u16,
    /// The file that names its process while it runs.
    noted: PathBuf,
}

impl DevProcess {
    /// Starts a server in memory, on a free port of `127.0.0.1`, with no web interface, with time skipped where an execution asks for it, with no setting of `TEMPORAL_*` read from the environment, and with an empty file of the tests' own as the environment file of Temporal's command-line tool, so that no person's own file of it is read. It writes its process's id to the tests' own folder of `target`, as `temporal-<id>`, which is removed once the server has been stopped: a file left behind names a server that its test did not stop.
    pub(crate) fn start() -> Self {
        Self::at(free_port())
    }

    /// Starts a server as [`DevProcess::start`] does, on the port `port` of `127.0.0.1`.
    pub(crate) fn at(port: u16) -> Self {
        let empty = format!("{}/empty-env.yaml", env!("CARGO_TARGET_TMPDIR"));
        std::fs::write(&empty, "").unwrap();
        let mut command = Command::new(TEMPORAL);
        command.args(["server", "start-dev", "--ip", "127.0.0.1", "--port"]);
        command.arg(port.to_string());
        command.args(["--headless", "--log-level", "never"]);
        command.args([
            "--dynamic-config-value",
            "frontend.WorkflowTimeSkippingEnabled=true",
        ]);
        command.arg("--env-file").arg(&empty);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("TEMPORAL_") {
                command.env_remove(name);
            }
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let child = command.spawn().unwrap();
        let noted = PathBuf::from(format!(
            "{}/temporal-{}",
            env!("CARGO_TARGET_TMPDIR"),
            child.id()
        ));
        std::fs::write(&noted, port.to_string()).unwrap();
        Self {
            child: Mutex::new(child),
            port,
            noted,
        }
    }

    /// Returns a server started as [`DevProcess::at`] starts one on `port`, once a connection to its port is made while its process runs, starting one again on the port where one ends first, at most [`STARTS`]; fails where each ended first, saying how each ended, or where one makes no connection within [`READY`].
    pub(crate) fn listening_at(port: u16) -> Self {
        let mut ended = Vec::new();
        for _ in 0..STARTS {
            let server = Self::at(port);
            match server.listened() {
                Ok(()) => return server,
                Err(status) => ended.push(status),
            }
        }
        panic!("each development server on the port {port} ended before it listened: {ended:?}");
    }

    /// Returns a server started as [`DevProcess::start`] starts one, once it listens, as [`DevProcess::listening_at`] says, each on a port free as it is chosen.
    pub(crate) fn listening() -> Self {
        let mut ended = Vec::new();
        for _ in 0..STARTS {
            let server = Self::start();
            match server.listened() {
                Ok(()) => return server,
                Err(status) => ended.push(status),
            }
        }
        panic!("each development server ended before it listened: {ended:?}");
    }

    /// Returns the port of its front end.
    pub(crate) const fn port(&self) -> u16 {
        self.port
    }

    /// Returns where its front end is reached: `127.0.0.1`, a colon and its port.
    pub(crate) fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// Returns how the server's process ended, or none while it runs.
    pub(crate) fn ended(&self) -> Option<ExitStatus> {
        self.child().try_wait().unwrap()
    }

    /// Returns once a connection to the server's port is made while its process runs, within [`READY`], or how its process ended where it ended first.
    #[expect(
        clippy::disallowed_methods,
        reason = "the tests wait on a process of their own, and no clock is handed to it"
    )]
    fn listened(&self) -> Result<(), ExitStatus> {
        // A channel that nobody sends on paces the tries.
        let ((_tell, pace), started) = (channel::<()>(), Instant::now());
        loop {
            if let Some(ended) = self.ended() {
                return Err(ended);
            }
            if TcpStream::connect(("127.0.0.1", self.port)).is_ok() && self.ended().is_none() {
                return Ok(());
            }
            assert!(
                started.elapsed() < READY,
                "the development server on the port {} made no connection within {READY:?}",
                self.port
            );
            let _paced = pace.recv_timeout(TRIED_AGAIN);
        }
    }

    /// Returns the server's process.
    fn child(&self) -> MutexGuard<'_, Child> {
        self.child.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for DevProcess {
    /// Stops the server, waits for its process to end, and then removes the file that names it.
    fn drop(&mut self) {
        let mut child = self.child();
        let _ = child.kill();
        if child.wait().is_ok() {
            let _ = std::fs::remove_file(&self.noted);
        }
    }
}
