// SPDX-License-Identifier: Apache-2.0
//! The built program run as a server, on a port that the system chooses, in a folder of its own, where a server in development makes its store: its lines read as they come, its calls written byte for byte, its signals sent as a person or an orchestrator sends them. It is killed when a test ends, so that none leaves a server behind.
//!
//! The form is that of the tests of the program of <https://github.com/multistable/munus> at 8c0eb0e6115935a207ba2dc3b6b13d6971b142ca.

use std::io::{BufRead as _, BufReader, PipeReader, PipeWriter, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use runner::Case;
use serde_json::{Value, json};

use crate::shared::folder;

/// How long a test waits for the server to say something, to answer or to end, before it fails: well past a whole drain.
pub(crate) const PATIENCE: Duration = Duration::from_secs(30);

/// How long a test waits before it looks again.
const PAUSE: Duration = Duration::from_millis(10);

/// The words of a start in development on a port of `127.0.0.1` that the system chooses.
pub(crate) const DEVELOPMENT: [&str; 2] = ["--listen", "127.0.0.1:0"];

/// The last event of a server that a signal stopped: it ended well, and nothing follows.
pub(crate) const END: &str = r#"{"event":"end","ok":true,"next_actions":[]}"#;

/// The `timeout_seconds` that the tests' thin workflow states on its `refund`: a day, so that no limit of an attempt that no worker is handed comes before a test ends.
pub(crate) const A_DAY: u32 = 86_400;

/// Returns the runner port's case `thin_big`: the thin workflow, with an order of 500 cents.
pub(crate) fn thin_big() -> Case {
    runner::case("thin_big").unwrap()
}

/// Returns the document of the runner port's thin workflow, its `refund` stating a `timeout_seconds` of [`A_DAY`], with each member of `with` given to the refund's own.
pub(crate) fn thin(with: &Value) -> Value {
    let mut document: Value = serde_json::from_str(thin_big().document).unwrap();
    let nodes = document["nodes"].as_array_mut().unwrap();
    let refund = (nodes.iter_mut())
        .find(|node| node["id"] == "refund")
        .unwrap();
    refund["timeout_seconds"] = json!(A_DAY);
    for (member, value) in with.as_object().unwrap() {
        refund["with"][member] = value.clone();
    }
    document
}

/// Returns the body of a worker's `take` of `shop.refund@1`, of one job, which waits `wait_seconds`.
pub(crate) fn take(wait_seconds: u64) -> Value {
    json!({
        "protocol": 1,
        "name": "refunds-1",
        "build": "4fc4313",
        "kinds": ["shop.refund@1"],
        "max_jobs": 1,
        "wait_seconds": wait_seconds,
    })
}

/// What a call was answered.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Answer {
    /// Its status.
    pub(crate) status: u16,
    /// Its head, in lower case.
    head: String,
    /// Its body.
    pub(crate) body: Vec<u8>,
}

impl Answer {
    /// Returns the reason of an answer that is a problem, or an empty text where it is not one.
    pub(crate) fn reason(&self) -> String {
        let problem = (self.header("content-type") == "application/problem+json")
            .then(|| serde_json::from_slice::<serde_json::Value>(&self.body).ok())
            .flatten();
        let reason = problem
            .as_ref()
            .and_then(|problem| problem["reason"].as_str());
        reason.unwrap_or_default().to_owned()
    }

    /// Returns the body read as JSON.
    ///
    /// # Panics
    ///
    /// Where the body is not JSON.
    pub(crate) fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap()
    }

    /// Returns the value of the header `name`, or an empty text where the answer has none.
    pub(crate) fn header(&self, name: &str) -> &str {
        (self.head.lines())
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
            .unwrap_or_default()
    }
}

/// How many servers the tests of this program have started, so that each starts in a folder of its own.
static STARTED: AtomicUsize = AtomicUsize::new(0);

/// A server that the built program runs.
pub(crate) struct Running {
    /// The program's process.
    child: Child,
    /// The lines of its standard output, as they come, until it closes.
    lines: Receiver<String>,
}

impl Running {
    /// Runs `kinegraph serve` followed by `words`, with no variable, in an empty folder of its own.
    pub(crate) fn start(words: &[&str]) -> Self {
        let started = STARTED.fetch_add(1, Ordering::Relaxed);
        Self::start_in(&folder(&format!("running-{started}")), words)
    }

    /// Runs `kinegraph serve` followed by `words`, with no variable, in the folder `at`, from which a relative path of the settings is read.
    pub(crate) fn start_in(at: &Path, words: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
            .arg("serve")
            .args(words)
            .env_clear()
            .current_dir(at)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        let (tell, lines) = channel();
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                if tell.send(line).is_err() {
                    break;
                }
            }
        });
        Self { child, lines }
    }

    /// Runs a server on a port of `127.0.0.1` that the system chooses, and returns it with its address, once it says that it listens there.
    ///
    /// # Panics
    ///
    /// Where it listens on any other address: it would be open to other machines.
    pub(crate) fn ready() -> (Self, SocketAddr) {
        Self::ready_given(&["--listen", "127.0.0.1:0"])
    }

    /// Runs `kinegraph serve` followed by `words`, which give it a port of `127.0.0.1` that the system chooses, and returns it with its address, once it says that it listens there.
    ///
    /// # Panics
    ///
    /// Where it listens on any other address: it would be open to other machines.
    pub(crate) fn ready_given(words: &[&str]) -> (Self, SocketAddr) {
        Self::listening(Self::start(words))
    }

    /// Runs `kinegraph serve` followed by `words` in the folder `at`, as [`Running::ready_given`] does.
    ///
    /// # Panics
    ///
    /// Where it listens on any other address than one of `127.0.0.1`.
    pub(crate) fn ready_in(at: &Path, words: &[&str]) -> (Self, SocketAddr) {
        Self::listening(Self::start_in(at, words))
    }

    /// Returns `running` with its address, once it says that it listens there.
    fn listening(running: Self) -> (Self, SocketAddr) {
        let line = running.lines.recv_timeout(PATIENCE).unwrap();
        (running, address(&line))
    }

    /// Runs a server on a port of `127.0.0.1` that the system chooses, with its standard output on a pipe that the test holds and that is read up to `ready` alone, and returns it with its address, the pipe's end that reads and a second end that writes, with which a test fills the pipe.
    ///
    /// # Panics
    ///
    /// Where it listens on any other address than one of `127.0.0.1`.
    pub(crate) fn held() -> (Self, SocketAddr, PipeReader, PipeWriter) {
        let (reader, writer) = std::io::pipe().unwrap();
        let filler = writer.try_clone().unwrap();
        let started = STARTED.fetch_add(1, Ordering::Relaxed);
        let child = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
            .args(["serve", "--listen", "127.0.0.1:0"])
            .env_clear()
            .current_dir(folder(&format!("running-{started}")))
            .stdout(writer)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let (tell, read) = channel();
        std::thread::spawn(move || {
            let mut reader = reader;
            let (mut line, mut byte) = (Vec::new(), [0]);
            while line.last() != Some(&b'\n') && reader.read_exact(&mut byte).is_ok() {
                line.push(byte[0]);
            }
            let _told = tell.send((String::from_utf8(line).unwrap(), reader));
        });
        // No line is read after `ready`: what it says is in the pipe alone.
        let (_none, lines) = channel();
        let running = Self { child, lines };
        let (line, reader) = read.recv_timeout(PATIENCE).unwrap();
        (running, address(&line), reader, filler)
    }

    /// Returns the next line of the server's standard output, or none where it writes none within `time`.
    pub(crate) fn line(&self, time: Duration) -> Option<String> {
        self.lines.recv_timeout(time).ok()
    }

    /// Sends the server the signal `name`, as `kill -<name>` does.
    pub(crate) fn signal(&self, name: &str) {
        let sent = Command::new("kill")
            .arg(format!("-{name}"))
            .arg(self.child.id().to_string())
            .status()
            .unwrap();
        assert!(sent.success());
    }

    /// Returns how the program ended, or none where it did not within `time`.
    pub(crate) fn ended(&mut self, time: Duration) -> Option<ExitStatus> {
        let mut ended = None;
        within(time, || {
            ended = self.child.try_wait().unwrap();
            ended.is_some()
        });
        ended
    }

    /// Returns the lines of its standard error, its log, as they come, until it closes; once they are taken, [`Running::rest`] is not asked.
    pub(crate) fn log(&mut self) -> Receiver<String> {
        let log = BufReader::new(self.child.stderr.take().unwrap());
        let (tell, lines) = channel();
        std::thread::spawn(move || {
            for line in log.lines().map_while(Result::ok) {
                if tell.send(line).is_err() {
                    break;
                }
            }
        });
        lines
    }

    /// Returns what the program, which has ended, wrote since it was last read: the rest of its standard output, and its standard error.
    pub(crate) fn rest(&mut self) -> (Vec<String>, String) {
        let mut errors = String::new();
        let mut stream = self.child.stderr.take().unwrap();
        stream.read_to_string(&mut errors).unwrap();
        (self.lines.iter().collect(), errors)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _killed = self.child.kill();
        let _waited = self.child.wait();
    }
}

/// Returns the address that `line`, a server's `ready`, says that it listens on.
///
/// # Panics
///
/// Where the line is no `ready` of `kinegraph serve`, or the address is not one of `127.0.0.1`.
fn address(line: &str) -> SocketAddr {
    let ready: serde_json::Value = serde_json::from_str(line).unwrap();
    assert_eq!(
        (&ready["event"], &ready["format_version"], &ready["command"]),
        (&"ready".into(), &1.into(), &"kinegraph serve".into())
    );
    let url = ready["url"].as_str().unwrap();
    let address: SocketAddr = url.strip_prefix("http://").unwrap().parse().unwrap();
    assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
    address
}

/// Says whether `holds` comes to hold within `time`, looked at every few milliseconds.
#[expect(
    clippy::disallowed_methods,
    reason = "the tests hold how long the program takes, and no clock is handed to it"
)]
pub(crate) fn within(time: Duration, mut holds: impl FnMut() -> bool) -> bool {
    // A channel that nobody sends on paces the looks.
    let ((_tell, pace), started) = (channel::<()>(), Instant::now());
    while !holds() {
        if started.elapsed() >= time {
            return false;
        }
        let _paced = pace.recv_timeout(PAUSE);
    }
    true
}

/// Returns a connection to `address` on which `bytes` are written, and nothing read yet.
pub(crate) fn opened(address: SocketAddr, bytes: &[u8]) -> TcpStream {
    let mut stream = TcpStream::connect(address).unwrap();
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    stream.write_all(bytes).unwrap();
    stream
}

/// Returns the answer of the server at `address` to a call of `method` on `path` that carries `body`.
///
/// # Panics
///
/// Where the connection is reset, or closes with no whole answer.
pub(crate) fn call(address: SocketAddr, method: &str, path: &str, body: &[u8]) -> Answer {
    sent(address, &format!("{method} {path}"), "", body)
}

/// Returns the answer of the server at `address` to a call whose line opens with `asked`, its method and its path, with the header lines `headers`, each ending in a line break, and that carries `body`.
///
/// # Panics
///
/// Where the connection is reset, or closes with no whole answer.
pub(crate) fn sent(address: SocketAddr, asked: &str, headers: &str, body: &[u8]) -> Answer {
    answered(opened(address, &request(address, asked, headers, body)))
}

/// Returns the bytes of a call to the server at `address` whose line opens with `asked`, its method and its path, with the header lines `headers`, each ending in a line break, and that carries `body`.
pub(crate) fn request(address: SocketAddr, asked: &str, headers: &str, body: &[u8]) -> Vec<u8> {
    let length = body.len();
    let head =
        format!("{asked} HTTP/1.1\r\nhost: {address}\r\n{headers}content-length: {length}\r\n\r\n");
    [head.as_bytes(), body].concat()
}

/// Returns the answer of the server at `address` to `call`, a context and its call's name, in `shop`, with the header lines `headers` and the body `body`.
///
/// # Panics
///
/// Where the connection is reset, or closes with no whole answer.
pub(crate) fn posted(address: SocketAddr, call: &str, headers: &str, body: &[u8]) -> Answer {
    sent(
        address,
        &format!("POST /v1/spaces/shop/{call}"),
        headers,
        body,
    )
}

/// Returns the answer of the server at `address` to a call whose line opens with `asked`, its method and its path, whose head declares a body of `length` bytes, none of which is sent: for a body that the server refuses by its head alone.
///
/// # Panics
///
/// Where the connection is reset, or closes with no whole answer.
pub(crate) fn declared(address: SocketAddr, asked: &str, length: usize) -> Answer {
    let head = format!("{asked} HTTP/1.1\r\nhost: {address}\r\ncontent-length: {length}\r\n\r\n");
    answered(opened(address, head.as_bytes()))
}

/// Returns the answer of the server at `address` to `GET` of `path`, or none where the server gives none: where the address refuses a connection, where the connection is reset or closes with nothing written, as it is where the server ends while it is taken, and where no answer comes within the tests' patience.
///
/// # Panics
///
/// Where the connection closes with part of an answer.
pub(crate) fn got(address: SocketAddr, path: &str) -> Option<Answer> {
    let head = request(address, &format!("GET {path}"), "", b"");
    let mut stream = TcpStream::connect(address).ok()?;
    stream.set_read_timeout(Some(PATIENCE)).unwrap();
    let mut raw = Vec::new();
    stream.write_all(&head).ok()?;
    stream.read_to_end(&mut raw).ok()?;
    (!raw.is_empty()).then(|| parsed(&raw))
}

/// Returns the answer read on `stream` to its end.
///
/// # Panics
///
/// Where the connection is reset, or closes with no whole answer.
pub(crate) fn answered(mut stream: TcpStream) -> Answer {
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    parsed(&raw)
}

/// Returns the answer that `raw` holds whole: its head, then its body.
///
/// # Panics
///
/// Where `raw` holds no whole head.
fn parsed(raw: &[u8]) -> Answer {
    let end = (raw.windows(4))
        .position(|bytes| bytes == b"\r\n\r\n")
        .unwrap();
    let head = String::from_utf8(raw[..end].to_vec()).unwrap();
    Answer {
        status: head.split(' ').nth(1).unwrap().parse().unwrap(),
        head: head.to_ascii_lowercase(),
        body: raw[end + 4..].to_vec(),
    }
}
