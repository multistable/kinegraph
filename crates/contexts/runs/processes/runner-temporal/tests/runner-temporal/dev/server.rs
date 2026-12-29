// SPDX-License-Identifier: Apache-2.0
//! Temporal's development server that a test starts, as `process.rs`, beside it, starts its process, with a client of Temporal's once it answers; started again where one ends before it answers.

use std::process::ExitStatus;

use temporalio_client::{Client, ClientOptions, Connection, ConnectionOptions, Url};

pub(crate) use crate::dev_process::NAMESPACE;
use crate::dev_process::{DevProcess, READY, STARTS, TRIED_AGAIN};
use crate::limits::begins;

/// A development server of Temporal's, started for one test and stopped once it is dropped.
pub(crate) struct DevServer {
    /// Its process.
    process: DevProcess,
}

impl DevServer {
    /// Starts servers as [`DevProcess::start`] does, one after another, until one answers, at most [`STARTS`], and returns it with a client of its namespace `default`; fails where each ended before it answered, saying how each stands. A server's port is free as it is chosen, as [`free_port`](crate::dev_process::free_port) says, and a process that names it may take it before the server starts.
    pub(crate) async fn answering() -> (Self, Client) {
        begins("the start of a development server");
        let mut ended = Vec::new();
        for _ in 0..STARTS {
            let server = Self {
                process: DevProcess::start(),
            };
            match server.answered().await {
                Ok(client) => return (server, client),
                Err(_) => ended.push(server.process.stands()),
            }
        }
        panic!(
            "each development server ended before it answered:\n{}",
            ended.join("\n")
        );
    }

    /// Returns a server started as [`DevProcess::at`] starts one on `port`, once it answers, and a client of it, starting one again on the port where one ends before it answers, as [`DevServer::answering`] does.
    pub(crate) async fn answering_at(port: u16) -> (Self, Client) {
        begins("the start of a development server");
        let mut ended = Vec::new();
        for _ in 0..STARTS {
            let server = Self {
                process: DevProcess::at(port),
            };
            match server.answered().await {
                Ok(client) => return (server, client),
                Err(_) => ended.push(server.process.stands()),
            }
        }
        panic!(
            "each development server on the port {port} ended before it answered:\n{}",
            ended.join("\n")
        );
    }

    /// Returns the port of its front end.
    pub(crate) const fn port(&self) -> u16 {
        self.process.port()
    }

    /// Returns where its front end is reached: `127.0.0.1`, a colon and its port.
    pub(crate) fn address(&self) -> String {
        self.process.address()
    }

    /// Returns a client of the server's namespace `default`, once the server answers one, which it does within [`READY`], or how the server's process ended where it ended first.
    async fn answered(&self) -> Result<Client, ExitStatus> {
        let target = Url::parse(&format!("http://{}", self.address())).unwrap();
        let connecting = async {
            loop {
                if let Some(ended) = self.process.ended() {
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
