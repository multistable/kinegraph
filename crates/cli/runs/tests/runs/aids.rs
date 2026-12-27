// SPDX-License-Identifier: Apache-2.0
//! What the leaves' tests share: a server that answers its calls one after another, each where it comes within a stated time, with the answer that its test gives, a reply, a problem or none, and keeps the body that each was asked; a leaf's description with a time of the test's own; and what the program hands a leaf. The library's test server, `desk.rs`, judges each call by the worker's schema, and refuses a call of a leaf of runs, which is no worker's.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::net::TcpStream;
use std::num::NonZeroU32;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

use cli_client::{Asking, Client, Files, Options, Variables};
use kinegraph_cli_runs::Leaf;
use output::{Lasting, Leaf as Fields, LeafDescription};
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

/// Returns `leaf`'s description, with its time `seconds` in place of the time that it states.
pub(crate) fn timed(leaf: Leaf, seconds: NonZeroU32) -> LeafDescription {
    let mut fields: Fields = leaf.description().unwrap().leaf().clone();
    if let Lasting::Finishes {
        result: _,
        timeout_seconds,
    } = &mut fields.lasting
    {
        *timeout_seconds = seconds;
    }
    LeafDescription::new(fields).unwrap()
}

/// How long a server of a test waits for each call, and for each read of what it is asked, and its test for the bodies that it was asked: a leaf that never calls fails its test by then, and does not hang it.
const WAIT: Duration = Duration::from_secs(30);

/// What a server of a test answers one call with.
pub(crate) enum Answer {
    /// `200`, with this JSON body.
    Reply(Value),
    /// A problem, this body, as `application/problem+json`, with the status that its `status` names.
    Problem(Value),
    /// Nothing: the call's connection is held open, unanswered, until the leaf lets it go or [`WAIT`] passes.
    Silent,
}

/// A server that answers its calls one after another, on a thread of its own.
pub(crate) struct Answering {
    /// Its address, `http://` and the port of this machine that it listens on.
    pub(crate) address: String,
    /// Where the thread that answers gives the bodies that it was asked, or why it was asked fewer.
    asked: Receiver<Result<Vec<Value>, String>>,
}

impl Answering {
    /// Serves one call, answered `200` with `reply` as its JSON body, where it comes within [`WAIT`].
    pub(crate) fn with(reply: &Value) -> Self {
        Self::each(vec![Answer::Reply(reply.clone())])
    }

    /// Serves one call for each of `answers`, in their order, each answered as it says where it comes within [`WAIT`], and then stops listening.
    pub(crate) fn each(answers: Vec<Answer>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (sender, asked) = mpsc::channel();
        thread::spawn(move || {
            let mut bodies = Vec::new();
            let mut held = None;
            let answered = served(&listener, answers, &mut bodies, &mut held);
            drop(listener);
            let _ = sender.send(answered.map(|()| bodies));
            if let Some(mut stream) = held {
                // The silent call's connection stays open until its leaf lets it go.
                let _ = stream.read(&mut [0; 1]);
            }
        });
        Self { address, asked }
    }

    /// Returns the body that the server was asked, once it has answered its one call.
    ///
    /// # Panics
    ///
    /// Where the server was not asked exactly one call within [`WAIT`] that it reads.
    pub(crate) fn asked(self) -> Value {
        let [body] = <[Value; 1]>::try_from(self.asked_each()).unwrap();
        body
    }

    /// Returns the bodies that the server was asked, in their order, once it has answered each call.
    ///
    /// # Panics
    ///
    /// Where the server was not asked each call within [`WAIT`], or one that it reads.
    pub(crate) fn asked_each(self) -> Vec<Value> {
        match self.asked.recv_timeout(WAIT) {
            Ok(Ok(bodies)) => bodies,
            Ok(Err(why)) => panic!("the server was not asked each call that it reads: {why}"),
            Err(error) => panic!("the server was asked nothing within {WAIT:?}: {error}"),
        }
    }
}

/// Takes one call on `listener` for each of `answers`, each to come within [`WAIT`], answers it as it says, and keeps the body of each in `bodies`; the connection of a silent call is kept in `held`.
fn served(
    listener: &TcpListener,
    answers: Vec<Answer>,
    bodies: &mut Vec<Value>,
    held: &mut Option<TcpStream>,
) -> Result<(), String> {
    let said = |error: std::io::Error| error.to_string();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(said)?;
    let listener = runtime
        .block_on(async { tokio::net::TcpListener::from_std(listener.try_clone()?) })
        .map_err(said)?;
    for answer in answers {
        let stream = runtime.block_on(async {
            let (stream, _) = tokio::time::timeout(WAIT, listener.accept())
                .await
                .map_err(|_| format!("no call came within {WAIT:?}"))?
                .map_err(said)?;
            stream.into_std().map_err(said)
        })?;
        stream.set_nonblocking(false).map_err(said)?;
        stream.set_read_timeout(Some(WAIT)).map_err(said)?;
        let mut reader = BufReader::new(stream);
        bodies.push(body_of(&mut reader)?);
        let (status, kind, reply) = match answer {
            Answer::Reply(reply) => ("200 OK".to_owned(), "application/json", reply.to_string()),
            Answer::Problem(problem) => (
                format!("{} Refused", problem["status"]),
                "application/problem+json",
                problem.to_string(),
            ),
            Answer::Silent => {
                *held = Some(reader.into_inner());
                return Ok(());
            }
        };
        let written = format!(
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        reader
            .get_mut()
            .write_all(written.as_bytes())
            .map_err(said)?;
    }
    Ok(())
}

/// Returns the JSON body of the request that `reader` reads: each read of its headers and its body ends where nothing comes for [`WAIT`].
fn body_of(reader: &mut BufReader<TcpStream>) -> Result<Value, String> {
    let said = |error: std::io::Error| error.to_string();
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
    serde_json::from_slice(&body).map_err(|error| error.to_string())
}
