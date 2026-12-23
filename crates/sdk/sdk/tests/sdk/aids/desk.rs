// SPDX-License-Identifier: Apache-2.0
//! The test server that a worker's calls are made to, on this machine, the Python package's twin, which writes the replies of `replies.rs`.
//!
//! The test server answers each request with the next reply that its test gives it for that call, or else the next that it gives for any, on a thread of its own for each connection, and keeps what it was asked, and when. It writes each reply when the reply says: a reply held for a call waits on the calls that it was asked, not on the clock, and one held past its longest is written with a fault that fails its test. It is written from the worker calls' schemas: it judges each body that it is asked by the schema of its call, and each reply that it writes whole, with a JSON body, as a worker's client reads it: by the schema of the call's reply where its status is `200`, and of a problem where it is another, whatever its `Content-Type`. A test that it served fails with each fault, by the call's name and the pointer of the fault, where the server is dropped. Over TLS it serves the configuration that its test gives it, as `given.rs` makes one. The library's own tests of its worker read this file too, beside the loop: it names nothing of the library, so that both trees build it.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rustls::{ServerConfig, ServerConnection, StreamOwned};
use serde_json::{Value, json};

use super::replies::Written;
pub(crate) use super::replies::{Reply, answered, go_on, raw};

/// The schema of the worker's calls.
const WORKER: &str = include_str!("../../../../../../contracts/schemas/worker.v1.json");

/// The schema of a problem.
const PROBLEM_SCHEMA: &str = include_str!("../../../../../../contracts/schemas/problem.v1.json");

/// What every refusal of the test server sends beside its problem.
pub(crate) const PROBLEM: (&str, &str) = ("Content-Type", "application/problem+json");

/// The definitions of `worker.v1.json` that each call's body and its reply are judged by.
pub(crate) const CALLS: [(&str, &str, &str); 3] = [
    ("take", "Take", "TakeReply"),
    ("beat", "Beat", "BeatReply"),
    ("settle", "Settle", "SettleReply"),
];

/// The longest that the test server holds a reply for what its test waits on, unless its test gives another through `Desk::holding_at_most`, after which it writes it and fails the test, so that no test waits for ever on a worker that never asks what it waits on.
const LONGEST_HOLD: Duration = Duration::from_secs(10);

/// Returns a server's refusal of a call as `unavailable`: the body of its 503.
pub(crate) fn unavailable() -> Value {
    problem(503, "transient", "unavailable", &json!({})).unwrap()
}

/// Returns a server's problem of a class and a reason, with the details that the test gives, or the faults of one that `problem.v1.json` refuses, so that no test serves a problem that no server writes.
pub(crate) fn problem(
    status: u16,
    code: &str,
    reason: &str,
    details: &Value,
) -> Result<Value, String> {
    let built = json!({
        "type": format!("/v1/reasons/{reason}"),
        "status": status,
        "title": format!("The {reason} title."),
        "code": code,
        "reason": reason,
        "details": details,
        "fix": format!("The {reason} fix."),
    });
    let faults = judged(
        &format!("a problem of `{reason}`"),
        &built,
        &serde_json::from_str(PROBLEM_SCHEMA).unwrap(),
    );
    if faults.is_empty() {
        Ok(built)
    } else {
        Err(faults.join("; "))
    }
}

/// A request that the test server was sent: its path, its headers and its body.
#[derive(Clone, Debug)]
pub(crate) struct Asked {
    /// The request's path.
    pub(crate) path: String,
    /// Its headers, each name in lower case.
    pub(crate) headers: HashMap<String, String>,
    /// Its body, read as JSON.
    pub(crate) body: Value,
    /// When it was asked, by the machine's clock.
    pub(crate) at: Instant,
}

impl Asked {
    /// Returns the call's name: the last segment of its path.
    pub(crate) fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or("")
    }
}

/// What the test server holds: the replies to give, what it was asked, and the faults found.
#[derive(Default)]
struct Held {
    /// The replies to any call, the next first.
    replies: VecDeque<Reply>,
    /// The replies to each call by its name, the next first, which come before those to any.
    by_call: HashMap<String, VecDeque<Reply>>,
    /// What it was asked, in order.
    asked: Vec<Asked>,
    /// The faults of what it was asked and answered.
    faults: Vec<String>,
    /// The longest that it holds a reply, where its test gave another through `Desk::holding_at_most`.
    longest_hold: Option<Duration>,
    /// How many replies it has begun to hold for a call or for its stop.
    holds: usize,
}

/// The stop of a test server, which a late reply waits on beside its wait.
#[derive(Default)]
struct Stop {
    /// Whether the server is stopped.
    stopped: Mutex<bool>,
    /// Rung where the server stops.
    rung: Condvar,
    /// Rung where the server is asked a call, where it begins to hold a reply, and where it stops, so that a reply held for a call wakes to the stop.
    asked: Condvar,
}

impl Stop {
    /// Returns whether the server is stopped.
    fn is_stopped(&self) -> bool {
        *self.stopped.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Stops the server, and wakes what waits on its stop.
    fn ring(&self) {
        *self.stopped.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.rung.notify_all();
    }

    /// Waits for a time, or until the server stops, and returns whether it stopped.
    fn wait(&self, wait: Duration) -> bool {
        let stopped = self.stopped.lock().unwrap_or_else(PoisonError::into_inner);
        let (stopped, _) = self
            .rung
            .wait_timeout_while(stopped, wait, |stopped| !*stopped)
            .unwrap_or_else(PoisonError::into_inner);
        *stopped
    }
}

/// Waits until the reply is to be written, and returns the fault of a hold that lasted its longest, if any.
fn waited(written: &Written, held: &Mutex<Held>, stop: &Stop, name: &str) -> Option<String> {
    let mut guard = held.lock().unwrap_or_else(PoisonError::into_inner);
    let longest = guard.longest_hold.unwrap_or(LONGEST_HOLD);
    match written {
        Written::Late(wait) => {
            drop(guard);
            stop.wait(*wait);
            None
        }
        Written::AtStop => {
            guard.holds += 1;
            stop.asked.notify_all();
            drop(guard);
            (!stop.wait(longest)).then(|| {
                format!("the reply to `{name}` was held for the server's stop, which did not come")
            })
        }
        Written::After(call, times) => {
            guard.holds += 1;
            stop.asked.notify_all();
            let (guard, _) = (stop.asked)
                .wait_timeout_while(guard, longest, |held| {
                    !stop.is_stopped() && asked_of(held, call) < *times
                })
                .unwrap_or_else(PoisonError::into_inner);
            let (seen, stopped) = (asked_of(&guard, call), stop.is_stopped());
            (seen < *times && !stopped).then(|| {
                format!("the reply to `{name}` was held for `{call}` asked {times} times, and it was asked {seen}")
            })
        }
    }
}

/// Returns how many times the test server was asked the call of the name given.
fn asked_of(held: &Held, call: &str) -> usize {
    (held.asked.iter())
        .filter(|asked| asked.name() == call)
        .count()
}

/// The threads that serve the connections that a test server took.
type Serving = Arc<Mutex<Vec<JoinHandle<()>>>>;

/// A test server on this machine, which answers each request with the next of its replies.
pub(crate) struct Desk {
    /// The address at which it is asked.
    pub(crate) address: String,
    /// What it holds, shared with its threads.
    held: Arc<Mutex<Held>>,
    /// Its stop.
    stop: Arc<Stop>,
    /// The thread that takes connections, and those that serve them, while the server runs.
    threads: Option<(JoinHandle<()>, Serving)>,
}

impl Desk {
    /// Serves a test server for as long as it lives, over TLS where a configuration is given, judging each call by the definitions of `calls`.
    pub(crate) fn serving_by(
        tls: Option<Arc<ServerConfig>>,
        calls: &'static [(&'static str, &'static str, &'static str)],
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let scheme = if tls.is_some() { "https" } else { "http" };
        let held = Arc::new(Mutex::new(Held::default()));
        let stop = Arc::new(Stop::default());
        let serving = Arc::new(Mutex::new(Vec::new()));
        let taking = {
            let (held, stop, serving) =
                (Arc::clone(&held), Arc::clone(&stop), Arc::clone(&serving));
            thread::spawn(move || {
                for stream in listener.incoming() {
                    if stop.is_stopped() {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    let (held, stop, tls) = (Arc::clone(&held), Arc::clone(&stop), tls.clone());
                    let one = thread::spawn(move || served(stream, tls, &held, &stop, calls));
                    serving
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(one);
                }
            })
        };
        Self {
            address: format!("{scheme}://127.0.0.1:{port}"),
            held,
            stop,
            threads: Some((taking, serving)),
        }
    }

    /// Serves a test server for as long as it lives, over TLS where a configuration is given.
    pub(crate) fn serving(tls: Option<Arc<ServerConfig>>) -> Self {
        Self::serving_by(tls, &CALLS)
    }

    /// Gives the test server the next reply that it writes.
    pub(crate) fn reply(&self, reply: Reply) {
        self.held().replies.push_back(reply);
    }

    /// Gives the test server the next reply that it writes to the call of the name given, which comes before the replies to any call.
    pub(crate) fn reply_to(&self, call: &str, reply: Reply) {
        (self.held().by_call.entry(call.to_owned()).or_default()).push_back(reply);
    }

    /// Has the test server hold a reply for what its test waits on for the time given at most, in place of `LONGEST_HOLD`: for a test of a hold that outlasts its longest, which would otherwise wait it out.
    pub(crate) fn holding_at_most(&self, longest: Duration) {
        self.held().longest_hold = Some(longest);
    }

    /// Returns the longest that the test server holds a reply for what its test waits on: `LONGEST_HOLD`, or what its test gave through `Desk::holding_at_most`.
    pub(crate) fn longest_hold(&self) -> Duration {
        self.held().longest_hold.unwrap_or(LONGEST_HOLD)
    }

    /// Waits until the test server has been asked as many calls as given, or for the time given at most, and returns whether it was.
    pub(crate) fn awaited(&self, calls: usize, within: Duration) -> bool {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let (held, _) = (self.stop.asked)
            .wait_timeout_while(held, within, |held| held.asked.len() < calls)
            .unwrap_or_else(PoisonError::into_inner);
        held.asked.len() >= calls
    }

    /// Waits until the test server has begun to hold as many replies for a call or for its stop as given, or for the time given at most, and returns whether it has: a reply held for a call waits from then on for the call, or for the stop.
    pub(crate) fn awaited_holds(&self, holds: usize, within: Duration) -> bool {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let (held, _) = (self.stop.asked)
            .wait_timeout_while(held, within, |held| held.holds < holds)
            .unwrap_or_else(PoisonError::into_inner);
        held.holds >= holds
    }

    /// Returns what the test server was asked, in order.
    pub(crate) fn asked(&self) -> Vec<Asked> {
        self.held().asked.clone()
    }

    /// Stops the test server and returns the faults of what it was asked and answered, which it then fails no test with.
    pub(crate) fn stopped(mut self) -> Vec<String> {
        self.halt();
        std::mem::take(&mut self.held().faults)
    }

    /// Returns what the test server holds.
    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Stops taking connections, wakes the thread that takes them with one of its own, and waits for each connection taken to be served.
    fn halt(&mut self) {
        let Some((taking, serving)) = self.threads.take() else {
            return;
        };
        self.stop.ring();
        // Wakes the replies held for a call, under the lock that each checks its wait in, so that none misses the stop.
        {
            let _held = self.held();
            self.stop.asked.notify_all();
        }
        let _ = TcpStream::connect(self.address.rsplit('/').next().unwrap_or_default());
        let _ = taking.join();
        let served = std::mem::take(&mut *serving.lock().unwrap_or_else(PoisonError::into_inner));
        for one in served {
            let _ = one.join();
        }
    }
}

impl Drop for Desk {
    /// Stops the test server, and fails the test with each fault of what it was asked and answered.
    fn drop(&mut self) {
        self.halt();
        let faults = std::mem::take(&mut self.held().faults);
        assert!(
            faults.is_empty() || thread::panicking(),
            "the test server was asked or answered out of its schemas: {}",
            faults.join("; ")
        );
    }
}

/// Serves one connection: reads its request, keeps and judges it, and writes the next reply. A connection that sends nothing for ten seconds is dropped, so that no test waits on it.
fn served(
    stream: TcpStream,
    tls: Option<Arc<ServerConfig>>,
    held: &Mutex<Held>,
    stop: &Stop,
    calls: &[(&str, &str, &str)],
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    match tls {
        None => answer(stream, held, stop, calls),
        Some(tls) => {
            let Ok(connection) = ServerConnection::new(tls) else {
                return;
            };
            answer(StreamOwned::new(connection, stream), held, stop, calls);
        }
    }
}

/// Answers one request on a connection, which is dropped where it holds no whole request, as one that does not verify the server's certificate.
fn answer<S: Read + Write>(
    stream: S,
    held: &Mutex<Held>,
    stop: &Stop,
    calls: &[(&str, &str, &str)],
) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.is_empty() {
        return;
    }
    let path = line.split(' ').nth(1).unwrap_or("").to_owned();
    let mut headers = HashMap::new();
    loop {
        let mut field = String::new();
        if reader.read_line(&mut field).is_err() || field.is_empty() {
            return;
        }
        let field = field.trim_end();
        if field.is_empty() {
            break;
        }
        if let Some((name, value)) = field.split_once(':') {
            headers.insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let length = headers
        .get("content-length")
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);
    let mut content = vec![0; length];
    if reader.read_exact(&mut content).is_err() {
        return;
    }
    let body: Value = serde_json::from_slice(&content).unwrap_or(Value::Null);
    let name = path.rsplit('/').next().unwrap_or("").to_owned();
    let call = calls.iter().find(|(called, _, _)| *called == name);
    let mut faults = match call {
        None => vec![format!("`{name}` is no call of `worker.v1.json`")],
        Some((_, asked, _)) => definition(asked).map_or_else(
            |error| vec![format!("the body of `{name}` could not be judged: {error}")],
            |by| judged(&format!("the body of `{name}`"), &body, &by),
        ),
    };
    let reply = {
        let mut held = held.lock().unwrap_or_else(PoisonError::into_inner);
        #[expect(
            clippy::disallowed_methods,
            reason = "the test server keeps when it was asked, which the tests of a worker's waits read"
        )]
        let at = Instant::now();
        held.asked.push(Asked {
            path,
            headers,
            body,
            at,
        });
        stop.asked.notify_all();
        let by_call = held.by_call.get_mut(&name).and_then(VecDeque::pop_front);
        by_call.or_else(|| held.replies.pop_front())
    };
    let Some(reply) = reply else {
        held.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .faults
            .push(format!("`{name}` was asked, and no reply was given"));
        return;
    };
    if let (Some((_, _, answer)), true) = (call, reply.judged) {
        faults.extend(reply_faults(&name, answer, &reply.bytes));
    }
    held.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .faults
        .extend(faults);
    if let Some(fault) = waited(&reply.written, held, stop, &name) {
        held.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .faults
            .push(fault);
    }
    let mut stream = reader.into_inner();
    let _ = stream.write_all(&reply.bytes);
    let _ = stream.flush();
}

/// Returns one definition of `worker.v1.json`, to be read alone: the schema's dialect and its definitions, and a reference to the one named, or why it cannot be read.
fn definition(defined: &str) -> Result<Value, String> {
    let whole: Value = serde_json::from_str(WORKER).map_err(|error| error.to_string())?;
    let alone = json!({"$schema": whole["$schema"], "$defs": whole["$defs"], "$ref": format!("#/$defs/{defined}")});
    jsonschema::validator_for(&alone).map_err(|error| error.to_string())?;
    Ok(alone)
}

/// Returns the fault of a value by a schema, as what is judged and the pointer of the fault.
fn judged(what: &str, value: &Value, by: &Value) -> Vec<String> {
    let Ok(validator) = jsonschema::validator_for(by) else {
        return vec![format!("{what} could not be judged")];
    };
    validator
        .iter_errors(value)
        .take(1)
        .map(|fault| {
            let pointer = fault.instance_path().to_string();
            let place = if pointer.is_empty() {
                "the root".to_owned()
            } else {
                format!("`{pointer}`")
            };
            format!("{what} does not pass at {place}: {fault}")
        })
        .collect()
}

/// Returns the faults of a reply to a call, where it is written whole with a JSON body.
///
/// It is judged as `Server::call` reads it: a reply of `200` by the definition of the call's reply, and one of any other status by `problem.v1.json`, whatever its `Content-Type`. A reply that is not one whole message, whose length is its body's, with a JSON body, is how a test serves what no server writes, and is not judged.
fn reply_faults(name: &str, answer: &str, written: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(written);
    let Some((head, content)) = text.split_once("\r\n\r\n") else {
        return Vec::new();
    };
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    let status = status_line.split(' ').nth(1).unwrap_or("");
    if !status_line.starts_with("HTTP/")
        || status.len() != 3
        || !status.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Vec::new();
    }
    let length = lines
        .filter_map(|field| field.split_once(':'))
        .find(|(field, _)| field.eq_ignore_ascii_case("content-length"))
        .map(|(_, value)| value.trim().to_owned());
    if length != Some(content.len().to_string()) {
        return Vec::new();
    }
    let Ok(value) = serde_json::from_str::<Value>(content) else {
        return Vec::new();
    };
    let what = format!("the reply to `{name}`");
    if status == "200" {
        definition(answer).map_or_else(
            |error| vec![format!("{what} could not be judged: {error}")],
            |by| judged(&what, &value, &by),
        )
    } else {
        judged(
            &what,
            &value,
            &serde_json::from_str(PROBLEM_SCHEMA).unwrap(),
        )
    }
}
