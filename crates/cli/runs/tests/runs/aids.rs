// SPDX-License-Identifier: Apache-2.0
//! What the leaves' tests share: a server that answers one call with the reply that its test gives, and keeps the body that it was asked; and what the program hands a leaf. The library's test server, `desk.rs`, judges each call by the worker's schema, and refuses a call of a leaf of runs, which is no worker's.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};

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

/// A server that answers one call, on a thread of its own.
pub(crate) struct Answering {
    /// Its address, `http://` and the port of this machine that it listens on.
    pub(crate) address: String,
    /// The thread that answers, which gives the body that it was asked.
    answers: JoinHandle<Value>,
}

impl Answering {
    /// Serves one call, answered `200` with `reply` as its JSON body.
    pub(crate) fn with(reply: &Value) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let reply = reply.to_string();
        let answers = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut length = 0;
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).unwrap();
                let header = header.trim_end().to_ascii_lowercase();
                if header.is_empty() {
                    break;
                }
                if let Some(value) = header.strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let written = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
                reply.len()
            );
            reader.get_mut().write_all(written.as_bytes()).unwrap();
            serde_json::from_slice(&body).unwrap()
        });
        Self { address, answers }
    }

    /// Returns the body that the server was asked, once it has answered.
    pub(crate) fn asked(self) -> Value {
        self.answers.join().unwrap()
    }
}
