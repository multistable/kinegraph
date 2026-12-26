// SPDX-License-Identifier: Apache-2.0
//! What the leaves' tests share: a server that answers one call, where it comes within a stated time, with the reply that its test gives, and keeps the body that it was asked; and what the program hands a leaf. The library's test server, `desk.rs`, judges each call by the worker's schema, and refuses a call of a leaf of runs, which is no worker's.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use cli_client::{Asking, Client, Files, Options, Variables};
use kinegraph_cli_runs::Leaf;
use output::LeafDescription;
use serde_json::{Map, Value};

/// Returns the line, as JSON, that the program makes of `leaf`, described by `description`, run with `args`, with no variable and no standard input.
pub(crate) fn line_of(leaf: Leaf, description: &LeafDescription, args: &Value) -> Value {
    let variables = HashMap::new();
    let args = args.as_object().unwrap();
    let asking = Asking {
        judged: Variables::judged(&variables, |member| args.contains_key(member)).unwrap(),
        variables: &variables,
        files: Files {
            folder: &|| None,
            input: None,
        },
    };
    let line = cli_client::line(&leaf, description, args, asking).unwrap();
    serde_json::from_str(&line.text().unwrap()).unwrap()
}

/// Returns the client that the program makes for a leaf told `server`, about the space `shop`.
pub(crate) fn client(server: &str) -> Client {
    let variables: HashMap<OsString, OsString> = HashMap::new();
    let mut options = Options::default();
    options.take("server", server).unwrap().unwrap();
    options.take("space", "shop").unwrap().unwrap();
    let judged = Variables::judged(&variables, |_| true).unwrap();
    Client::told(judged, options, &variables).unwrap()
}

/// Returns `value`, a JSON object, as the members of one.
pub(crate) fn members(value: &Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

/// How long a server of a test waits for its call, and for each read of what it is asked, and its test for the body that it was asked: a leaf that never calls fails its test by then, and does not hang it.
const WAIT: Duration = Duration::from_secs(30);

/// A server that answers one call, on a thread of its own.
pub(crate) struct Answering {
    /// Its address, `http://` and the port of this machine that it listens on.
    pub(crate) address: String,
    /// Where the thread that answers gives the body that it was asked, or why it was asked none.
    asked: Receiver<Result<Value, String>>,
}

impl Answering {
    /// Serves one call, answered `200` with `reply` as its JSON body, where it comes within [`WAIT`].
    pub(crate) fn with(reply: &Value) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let reply = reply.to_string();
        let (sender, asked) = mpsc::channel();
        thread::spawn(move || {
            let _ = sender.send(answered(listener, &reply));
        });
        Self { address, asked }
    }

    /// Returns the body that the server was asked, once it has answered.
    ///
    /// # Panics
    ///
    /// Where the server was asked nothing within [`WAIT`], or nothing that it reads.
    pub(crate) fn asked(self) -> Value {
        match self.asked.recv_timeout(WAIT) {
            Ok(Ok(body)) => body,
            Ok(Err(why)) => panic!("the server was asked nothing that it reads: {why}"),
            Err(error) => panic!("the server was asked nothing within {WAIT:?}: {error}"),
        }
    }
}

/// Takes one call on `listener`, which is to come within [`WAIT`], answers it `200` with `reply`, and returns the body that it was asked: each read of its headers and its body ends where nothing comes for [`WAIT`].
fn answered(listener: TcpListener, reply: &str) -> Result<Value, String> {
    let said = |error: std::io::Error| error.to_string();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(said)?;
    let stream = runtime.block_on(async {
        let listener = tokio::net::TcpListener::from_std(listener).map_err(said)?;
        let (stream, _) = tokio::time::timeout(WAIT, listener.accept())
            .await
            .map_err(|_| format!("no call came within {WAIT:?}"))?
            .map_err(said)?;
        stream.into_std().map_err(said)
    })?;
    stream.set_nonblocking(false).map_err(said)?;
    stream.set_read_timeout(Some(WAIT)).map_err(said)?;
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).map_err(said)?;
        let header = header.trim_end().to_ascii_lowercase();
        if header.is_empty() {
            break;
        }
        if let Some(value) = header.strip_prefix("content-length:") {
            length = value
                .trim()
                .parse::<usize>()
                .map_err(|error| error.to_string())?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).map_err(said)?;
    let written = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    );
    reader
        .get_mut()
        .write_all(written.as_bytes())
        .map_err(said)?;
    serde_json::from_slice(&body).map_err(|error| error.to_string())
}
