// SPDX-License-Identifier: Apache-2.0
//! A listener on a port of the loopback address, whose calls a script answers by their path; and calls written byte for byte on a connection of their own, with each answer read whole.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use hyper::body::Incoming;
use hyper::{Request, Response};
use kinegraph_listen::{Answers, Bounds, Came, Cut, Phases, Stop, read_off, run, whole};
use tokio::runtime::Runtime;
use tokio::sync::{Notify, oneshot};

/// How long a test waits for a whole answer, for a call to be held, for a run to return or for an address to refuse, before it fails.
const PATIENCE: Duration = Duration::from_secs(5);

/// How long a test waits before it asks an address again whether it refuses.
const PAUSE: Duration = Duration::from_millis(10);

/// The bounds that a test holds its listener to: a head of 16 KiB, a body of 1 KiB, a quarter of a second to send each, eight connections, and a second for a drain's calls in flight to end.
pub(crate) const QUICK: Bounds = Bounds {
    head: 16_384,
    head_time: Duration::from_millis(250),
    body: 1_024,
    body_time: Duration::from_millis(250),
    connections: 8,
    drain_time: Duration::from_secs(1),
};

/// The script: a call to `/whole` is answered with what its body came to, read whole. Every other call's body is read off first. Then one to `/held` is answered once the test lets it go, and any other is answered the listener's phase.
struct Script {
    /// The bounds that it reads a body off within.
    bounds: Bounds,
    /// The listener's phase.
    phases: Phases,
    /// What tells the test that a call is held.
    held: Arc<Notify>,
    /// What lets a held call go.
    let_go: Arc<Notify>,
}

impl Answers for Script {
    type Body = String;

    async fn answer(&self, request: Request<Incoming>) -> Result<Response<String>, Cut> {
        let (head, body) = request.into_parts();
        if head.uri.path() == "/whole" {
            return Ok(Response::new(
                match whole(&head, body, &self.bounds).await? {
                    Came::Whole(bytes) => format!("whole {}", String::from_utf8_lossy(&bytes)),
                    Came::Over => "over".to_owned(),
                },
            ));
        }
        read_off(&head, body, &self.bounds).await?;
        if head.uri.path() != "/held" {
            return Ok(Response::new(format!("{:?}", self.phases.now())));
        }
        self.held.notify_one();
        self.let_go.notified().await;
        Ok(Response::new("let go".to_owned()))
    }
}

/// A listener running on a thread of its own, on a runtime of one thread of its own, until it is stopped. Its runtime stands until the test ends, so that a connection that the run left behind is still held, and not closed with the runtime.
pub(crate) struct Listening {
    /// The address it listens on.
    pub(crate) address: SocketAddr,
    /// Its phase.
    pub(crate) phases: Phases,
    /// What tells the test that a call is held.
    held: Arc<Notify>,
    /// What lets a held call go.
    let_go: Arc<Notify>,
    /// What stops it, and how.
    stop: Option<oneshot::Sender<Stop>>,
    /// Told once its run returned.
    ran: Receiver<()>,
    /// What lets its runtime end.
    end: Sender<()>,
    /// Its thread.
    thread: Option<JoinHandle<()>>,
}

impl Listening {
    /// Starts a listener on a port of `127.0.0.1`, within `bounds`.
    pub(crate) fn start(bounds: Bounds) -> Self {
        let listening = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listening.local_addr().unwrap();
        listening.set_nonblocking(true).unwrap();
        let (phases, held, let_go) = (
            Phases::new(),
            Arc::new(Notify::new()),
            Arc::new(Notify::new()),
        );
        let script = Script {
            bounds,
            phases: phases.clone(),
            held: Arc::clone(&held),
            let_go: Arc::clone(&let_go),
        };
        let (stop, stopped) = oneshot::channel::<Stop>();
        let (tell, ran) = channel();
        let (end, ending) = channel::<()>();
        let telling = phases.clone();
        let thread = std::thread::spawn(move || {
            let runtime = standing();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listening).unwrap();
                let stop = async { stopped.await.unwrap_or(Stop::Now) };
                run(listener, Arc::new(script), bounds, telling, stop).await;
            });
            let _told = tell.send(());
            let _ended = ending.recv();
        });
        Self {
            address,
            phases,
            held,
            let_go,
            stop: Some(stop),
            ran,
            end,
            thread: Some(thread),
        }
    }

    /// Stops the listener as `stop` says, and returns at once, its run going on.
    pub(crate) fn stop(&mut self, stop: Stop) {
        if let Some(stopping) = self.stop.take() {
            let _sent = stopping.send(stop);
        }
    }

    /// Says whether its run returned in time.
    pub(crate) fn ran(&self) -> bool {
        self.ran.recv_timeout(PATIENCE).is_ok()
    }

    /// Says whether its address comes to refuse a connection in time.
    pub(crate) fn refuses(&self) -> bool {
        let asked = async {
            while TcpStream::connect(self.address).is_ok() {
                tokio::time::sleep(PAUSE).await;
            }
        };
        waited(async { tokio::time::timeout(PATIENCE, asked).await }).is_ok()
    }

    /// Returns once a call is held.
    ///
    /// # Panics
    ///
    /// Where none is held in time.
    pub(crate) fn holds(&self) {
        waited(async { tokio::time::timeout(PATIENCE, self.held.notified()).await })
            .expect("a call is held in time");
    }

    /// Lets the call that it holds go.
    pub(crate) fn let_go(&self) {
        self.let_go.notify_one();
    }

    /// Returns a connection on which `bytes` are written, and nothing read yet.
    pub(crate) fn opened(&self, bytes: &[u8]) -> TcpStream {
        let mut stream = TcpStream::connect(self.address).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        stream.write_all(bytes).unwrap();
        stream
    }

    /// Returns the answer to a call of `path` that carries `body`, sent whole before it is read.
    pub(crate) fn call(&self, path: &str, body: &[u8]) -> String {
        read(&mut self.opened(&bytes(path, body)))
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop(Stop::Now);
        let _ended = self.end.send(());
        if let Some(thread) = self.thread.take() {
            let _joined = thread.join();
        }
    }
}

/// Returns a call of `path` that carries `body`, as it is written on its connection.
pub(crate) fn bytes(path: &str, body: &[u8]) -> Vec<u8> {
    let length = body.len();
    let head = format!("POST {path} HTTP/1.1\r\nhost: here\r\ncontent-length: {length}\r\n\r\n");
    [head.as_bytes(), body].concat()
}

/// Returns what `stream` is answered, its line's status and its body, until the connection closes: empty where it closes with no answer.
///
/// # Panics
///
/// Where the connection is reset, or is neither answered nor closed in time.
pub(crate) fn read(stream: &mut TcpStream) -> String {
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let Some((head, body)) = raw.split_once("\r\n\r\n") else {
        return raw;
    };
    let status = head.split(' ').nth(1).unwrap_or_default();
    format!("{status} {body}").trim_end().to_owned()
}

/// Returns what `future` gives, on a runtime of one thread of its own.
pub(crate) fn waited<F: Future>(future: F) -> F::Output {
    standing().block_on(future)
}

/// Returns a runtime of one thread of its own.
fn standing() -> Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}
