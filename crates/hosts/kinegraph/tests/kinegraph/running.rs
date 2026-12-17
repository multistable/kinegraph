// SPDX-License-Identifier: Apache-2.0
//! The built program run as a server, on a port that the system chooses: its lines read as they come, its calls written byte for byte, its signals sent as a person or an orchestrator sends them. It is killed when a test ends, so that none leaves a server behind.
//!
//! The form is that of the tests of the program of <https://github.com/multistable/munus> at 8c0eb0e6115935a207ba2dc3b6b13d6971b142ca.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// How long a test waits for the server to say something, to answer or to end, before it fails: well past a whole drain.
pub(crate) const PATIENCE: Duration = Duration::from_secs(30);

/// How long a test waits before it looks again.
const PAUSE: Duration = Duration::from_millis(10);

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
    /// Returns the value of the header `name`, or an empty text where the answer has none.
    pub(crate) fn header(&self, name: &str) -> &str {
        (self.head.lines())
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
            .unwrap_or_default()
    }
}

/// A server that the built program runs.
pub(crate) struct Running {
    /// The program's process.
    child: Child,
    /// The lines of its standard output, as they come, until it closes.
    lines: Receiver<String>,
}

impl Running {
    /// Runs `kinegraph serve` followed by `words`, with no variable.
    pub(crate) fn start(words: &[&str]) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
            .arg("serve")
            .args(words)
            .env_clear()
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
    pub(crate) fn ready() -> (Self, SocketAddr) {
        let running = Self::start(&["--listen", "127.0.0.1:0"]);
        let line = running.lines.recv_timeout(PATIENCE).unwrap();
        let ready: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(ready["event"], "server.ready");
        let url = ready["url"].as_str().unwrap();
        let address = url.strip_prefix("http://").unwrap().parse().unwrap();
        (running, address)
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
        // A channel that nobody sends on paces the looks.
        let (_tell, pace) = channel::<()>();
        for _ in 0..time.as_millis() / PAUSE.as_millis() {
            if let Some(status) = self.child.try_wait().unwrap() {
                return Some(status);
            }
            let _paced = pace.recv_timeout(PAUSE);
        }
        None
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
    let length = body.len();
    let head =
        format!("{method} {path} HTTP/1.1\r\nhost: {address}\r\ncontent-length: {length}\r\n\r\n");
    let mut raw = Vec::new();
    let mut stream = opened(address, &[head.as_bytes(), body].concat());
    stream.read_to_end(&mut raw).unwrap();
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
