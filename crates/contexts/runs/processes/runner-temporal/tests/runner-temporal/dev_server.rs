// SPDX-License-Identifier: Apache-2.0
//! Temporal's development server that a test starts: the pinned `temporal`, alone, in memory, on a port of `127.0.0.1`, with time skipped where an execution asks for it, stopped with the test; started again where one ends before it answers.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use temporalio_client::{Client, ClientOptions, Connection, ConnectionOptions, Url};

/// The pinned `temporal`, as `cargo xtask doctor --install` puts it in the checkout's `target/tools`.
const TEMPORAL: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../../target/tools/bin/temporal"
);

/// The longest that a development server takes before it answers a client.
const READY: Duration = Duration::from_secs(30);

/// How long a test waits between two tries at a server that does not answer yet.
const TRIED_AGAIN: Duration = Duration::from_millis(100);

/// How many development servers a test starts, one after another, before it fails for none that answered.
const STARTS: usize = 3;

/// The namespace that the development server makes: the one where the tests' programs run.
pub(crate) const NAMESPACE: &str = "default";

/// Returns a port of `127.0.0.1` that is free as it is chosen.
pub(crate) fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

/// A development server of Temporal's, started for one test and stopped once it is dropped.
pub(crate) struct DevServer {
    /// Its process.
    child: Mutex<Child>,
    /// The port of its front end.
    port: u16,
    /// The file that names its process while it runs.
    noted: PathBuf,
}

impl DevServer {
    /// Starts a server in memory, on a free port of `127.0.0.1`, with no web interface, with time skipped where an execution asks for it, with no setting of `TEMPORAL_*` read from the environment, and with an empty file of the tests' own as the environment file of Temporal's command-line tool, so that no person's own file of it is read. It writes its process's id to the tests' own folder of `target`, as `temporal-<id>`, which is removed once the server has been stopped: a file left behind names a server that its test did not stop.
    pub(crate) fn start() -> Self {
        Self::at(free_port())
    }

    /// Starts a server as [`DevServer::start`] does, on the port `port` of `127.0.0.1`.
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

    /// Starts servers as [`DevServer::start`] does, one after another, until one answers, at most [`STARTS`], and returns it with a client of its namespace `default`; fails where each ended before it answered, saying how each ended. A server's port is free as it is chosen, and another process, such as another test's server, may take it before the server starts.
    pub(crate) async fn answering() -> (Self, Client) {
        let mut ended = Vec::new();
        for _ in 0..STARTS {
            let server = Self::start();
            match server.answered().await {
                Ok(client) => return (server, client),
                Err(status) => ended.push(status),
            }
        }
        panic!("each development server ended before it answered: {ended:?}");
    }

    /// Returns a server started as [`DevServer::at`] starts one on `port`, once it answers, and a client of it, starting one again on the port where one ends before it answers, as [`DevServer::answering`] does.
    pub(crate) async fn answering_at(port: u16) -> (Self, Client) {
        let mut ended = Vec::new();
        for _ in 0..STARTS {
            let server = Self::at(port);
            match server.answered().await {
                Ok(client) => return (server, client),
                Err(status) => ended.push(status),
            }
        }
        panic!("each development server on the port {port} ended before it answered: {ended:?}");
    }

    /// Returns the port of its front end.
    pub(crate) const fn port(&self) -> u16 {
        self.port
    }

    /// Returns where its front end is reached: `127.0.0.1`, a colon and its port.
    pub(crate) fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    /// Returns a client of the server's namespace `default`, once the server answers one, which it does within [`READY`], or how the server's process ended where it ended first.
    pub(crate) async fn answered(&self) -> Result<Client, ExitStatus> {
        let target = Url::parse(&format!("http://127.0.0.1:{}", self.port)).unwrap();
        let connecting = async {
            loop {
                if let Some(ended) = self.child().try_wait().unwrap() {
                    return Err(ended);
                }
                let options = ConnectionOptions::new(target.clone())
                    .identity("kinegraph-runner-temporal-tests".to_owned())
                    .build();
                if let Ok(connection) = Connection::connect(options).await {
                    return Ok(connection);
                }
                tokio::time::sleep(TRIED_AGAIN).await;
            }
        };
        let connection = tokio::time::timeout(READY, connecting).await.unwrap()?;
        Ok(Client::new(connection, ClientOptions::new(NAMESPACE).build()).unwrap())
    }
}

impl DevServer {
    /// Returns the server's process.
    fn child(&self) -> std::sync::MutexGuard<'_, Child> {
        self.child.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for DevServer {
    /// Stops the server, waits for its process to end, and then removes the file that names it.
    fn drop(&mut self) {
        let mut child = self.child();
        let _ = child.kill();
        if child.wait().is_ok() {
            let _ = std::fs::remove_file(&self.noted);
        }
    }
}
