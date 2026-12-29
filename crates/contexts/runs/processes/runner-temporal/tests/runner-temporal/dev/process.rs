// SPDX-License-Identifier: Apache-2.0
//! The process of Temporal's development server that a test starts, naming no type of Temporal's: the pinned `temporal`, alone, in memory, on a port of `127.0.0.1`, with time skipped where an execution asks for it, stopped with the test. The runner's tests reach it through `server.rs`, beside it, with a client of Temporal's; a suite that may name no library of Temporal's includes this file by its path, and finds the server ready once a connection to its port is made while its process runs.

use std::fs::File;
use std::io;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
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

/// How many lines of the end of what a development server wrote a test that fails says.
const LINES: usize = 20;

/// How many development servers this program of tests has started, by which each has a file of its own for what it writes.
static STARTED: AtomicU64 = AtomicU64::new(0);

/// Returns a port of `127.0.0.1` that is free as it is chosen, and that the system hands to no other bind of port 0 for the seconds that a server takes to bind it by its number, which it can at once: a connection to the port, which its own side closed first, waits there in the system's `TIME_WAIT`.
pub(crate) fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let mut asking = TcpStream::connect(address).unwrap();
    let (mut asked, _) = listener.accept().unwrap();
    // The side that closes first is the one that waits, once each has read the other's end.
    asked.shutdown(Shutdown::Write).unwrap();
    io::copy(&mut asking, &mut io::sink()).unwrap();
    asking.shutdown(Shutdown::Write).unwrap();
    io::copy(&mut asked, &mut io::sink()).unwrap();
    address.port()
}

/// Returns the last [`LINES`] lines of `text`.
pub(crate) fn last_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(LINES)..].join("\n")
}

/// The process of a development server of Temporal's, started for one test and stopped once it is dropped.
pub(crate) struct DevProcess {
    /// Its process.
    child: Mutex<Child>,
    /// The port of its front end.
    port: u16,
    /// The file that names its process while it runs.
    noted: PathBuf,
    /// The file that holds what it writes while it runs.
    output: PathBuf,
}

impl DevProcess {
    /// Starts a server in memory, on a free port of `127.0.0.1`, with no web interface, with time skipped where an execution asks for it, with no setting of `TEMPORAL_*` read from the environment, and with an empty file of the tests' own as the environment file of Temporal's command-line tool, so that no person's own file of it is read. It writes its process's id to the tests' own folder of `target`, as `temporal-<id>`, which is removed once the server has been stopped: a file left behind names a server that its test did not stop. What it writes, its errors alone beside its own few lines, goes to a file of its own there, removed with it, whose end a test that fails says.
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
        command.args(["--headless", "--log-level", "error"]);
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
        let output = PathBuf::from(format!(
            "{}/temporal-output-{}-{}",
            env!("CARGO_TARGET_TMPDIR"),
            std::process::id(),
            STARTED.fetch_add(1, Ordering::Relaxed)
        ));
        let written = File::create(&output).unwrap();
        command
            .stdin(Stdio::null())
            .stdout(written.try_clone().unwrap())
            .stderr(written);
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
            output,
        }
    }

    /// Returns a server started as [`DevProcess::at`] starts one on `port`, once a connection to its port is made while its process runs, however long that takes; or how its process ended, where it ended first, as where another process took the port.
    pub(crate) fn listening_at(port: u16) -> Result<Self, ExitStatus> {
        let server = Self::at(port);
        server.listened(None).map(|()| server)
    }

    /// Returns a server started as [`DevProcess::start`] starts one, once a connection to its port is made while its process runs, within [`READY`], starting one again on another port free as it is chosen where one ends first, at most [`STARTS`]; fails where each ended first, saying how each stands, or where one makes no connection within [`READY`].
    pub(crate) fn listening() -> Self {
        let mut ended = Vec::new();
        for _ in 0..STARTS {
            let server = Self::start();
            match server.listened(Some(READY)) {
                Ok(()) => return server,
                Err(_) => ended.push(server.stands()),
            }
        }
        panic!(
            "each development server ended before it listened:\n{}",
            ended.join("\n")
        );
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

    /// Returns how the server stands, as a test that fails says it: its port, whether its process runs or how it ended, and the last [`LINES`] lines of what it wrote, which are where to look and not by themselves the cause: a server that is well may write lines at the level `error` too as it starts, of its queue readers.
    pub(crate) fn stands(&self) -> String {
        let process = match self.ended() {
            Some(status) => format!("ended with {status}"),
            None => "still runs".to_owned(),
        };
        let written = std::fs::read(&self.output).unwrap_or_default();
        format!(
            "the development server on the port {} {process}; the end of what it wrote:\n{}",
            self.port,
            last_lines(&String::from_utf8_lossy(&written))
        )
    }

    /// Returns once a connection to the server's port is made while its process runs, within `ready` where it is given, or how its process ended where it ended first.
    #[expect(
        clippy::disallowed_methods,
        reason = "the tests wait on a process of their own, and no clock is handed to it"
    )]
    fn listened(&self, ready: Option<Duration>) -> Result<(), ExitStatus> {
        // A channel that nobody sends on paces the tries.
        let ((_tell, pace), started) = (channel::<()>(), Instant::now());
        loop {
            if let Some(ended) = self.ended() {
                return Err(ended);
            }
            if TcpStream::connect(("127.0.0.1", self.port)).is_ok() && self.ended().is_none() {
                return Ok(());
            }
            if let Some(ready) = ready {
                assert!(
                    started.elapsed() < ready,
                    "the development server on the port {} made no connection within {ready:?}",
                    self.port
                );
            }
            let _paced = pace.recv_timeout(TRIED_AGAIN);
        }
    }

    /// Returns the server's process.
    fn child(&self) -> MutexGuard<'_, Child> {
        self.child.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for DevProcess {
    /// Says how the server stands where its test is failing, stops it, waits for its process to end, and then removes the file that names it and the file of what it wrote.
    #[expect(
        clippy::print_stderr,
        reason = "a test that fails says how its server stands beside its panic, which libtest shows of a failed test alone"
    )]
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("{}", self.stands());
        }
        let mut child = self.child();
        let _ = child.kill();
        if child.wait().is_ok() {
            let _ = std::fs::remove_file(&self.noted);
            let _ = std::fs::remove_file(&self.output);
        }
    }
}
