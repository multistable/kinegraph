// SPDX-License-Identifier: Apache-2.0
//! What stands in for a Temporal that refuses, or for a proxy that answers in its place: a server of a test's own, on a port of `127.0.0.1` that the system chooses, over TLS or over none, which answers each call alike: with a status of gRPC's that is no success, in HTML, or with the head of an answer that it then cuts. It speaks no more of HTTP/2 (RFC 9113) than such an answer needs, a head, and a page or a reset where there is one, so that it needs no library for it.
//!
//! The certificate is made by `openssl`, as the tests of the worker's library over HTTP make theirs, whose file is read here by its path.

use std::io::{Read, Result, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs as _};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use rustls::{ServerConfig, ServerConnection, StreamOwned};

#[path = "../../../../../../../sdk/sdk/tests/sdk/aids/given.rs"]
#[expect(
    dead_code,
    reason = "these tests take the certificate, the folder that holds it and the runtime of one thread alone"
)]
pub(crate) mod given;

pub(crate) use given::{Folder, certified};

/// How a client opens HTTP/2, in bytes.
const PREFACE: usize = 24;

/// The type of a frame that holds a part of a body.
const DATA: u8 = 0;

/// The type of a frame that holds a head.
const HEADERS: u8 = 1;

/// The type of a frame that ends a call at once, and holds why.
const RESET: u8 = 3;

/// Why a call is ended at once, as HTTP/2 numbers it: an error of the server's own.
const INTERNAL_ERROR: [u8; 4] = [0, 0, 0, 2];

/// The type of a frame that holds settings.
const SETTINGS: u8 = 4;

/// The flag of settings that answer the other side's, and that of a head or a part of a body after which its sender sends no more of the call.
const LAST: u8 = 1;

/// The flag of a head that is whole in its frame.
const WHOLE: u8 = 4;

/// How much later than it is connected to a server takes a connection up that stands beside a dead address, as one far away does: the dead address has failed long before.
const LATER: Duration = Duration::from_millis(200);

/// What each call is answered with.
#[derive(Clone, Copy)]
pub(crate) enum Answer {
    /// A status in gRPC's own form, as Temporal answers.
    Grpc {
        /// Its code, by gRPC's number.
        code: u8,
        /// Its message, the server's own text.
        message: &'static str,
    },
    /// HTTP's status 401 in HTML, with no status of gRPC's, as a proxy before Temporal answers one who is not signed in: the page, or an empty text for none.
    Html(&'static str),
    /// The head of an answer in gRPC's own form, after which the server resets the call, before the answer's status, as a proxy may that loses Temporal.
    Cut,
}

/// Returns where a server listens that answers each call with `answer`, over TLS as `tls` says where it is some.
pub(crate) fn refusing(answer: Answer, tls: Option<Arc<ServerConfig>>) -> SocketAddr {
    answering(Duration::ZERO, answer, tls)
}

/// Returns where a server listens as [`refusing`] has it, one connection at a time, each taken up `later` than it is made, for as long as the test's program runs.
#[expect(
    clippy::disallowed_methods,
    reason = "a server far away takes its time by the wall's clock, as the connection of a dead address fails by it"
)]
fn answering(later: Duration, answer: Answer, tls: Option<Arc<ServerConfig>>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let tls = tls.map(|tls| {
        let mut tls = Arc::unwrap_or_clone(tls);
        tls.alpn_protocols.push(b"h2".to_vec());
        Arc::new(tls)
    });
    thread::spawn(move || {
        for stream in listener.incoming() {
            let stream = stream.unwrap();
            thread::sleep(later);
            // A client that leaves, as one does that does not take the certificate, is the test's to judge.
            let _left = match &tls {
                Some(tls) => {
                    let secured = ServerConnection::new(Arc::clone(tls)).unwrap();
                    answered(StreamOwned::new(secured, stream), answer)
                }
                None => answered(stream, answer),
            };
        }
    });
    address
}

/// Starts a server that answers each call with `answer` over TLS as `tls` says, [`LATER`] than it is connected to, and returns its address by a name that gives another address beside it, to which no connection can be made; fails where the name does not. The name is `localhost.`, with the dot that ends a whole name: macOS gives it an address of either family, and so does a Linux whose resolver answers for `localhost`, as systemd's does, where a hosts file alone does not. Temporal's library, which takes `localhost` for an address and no name, takes this one for a name.
pub(crate) fn beside_a_dead_one(answer: Answer, tls: Arc<ServerConfig>) -> String {
    let address = answering(LATER, answer, Some(tls));
    let named = format!("localhost.:{}", address.port());
    let given: Vec<SocketAddr> = (named.to_socket_addrs())
        .expect("this system finds an address of `localhost.`")
        .collect();
    let needs = "the test needs a name that gives, beside the server's address, one that refuses a connection, and this system gives";
    assert!(given.contains(&address), "{needs} {given:?}");
    let dead = |given: &SocketAddr| *given != address && TcpStream::connect(given).is_err();
    assert!(given.iter().any(dead), "{needs} {given:?}");
    named
}

/// Answers each call that comes over `stream` with `answer`, once the call has wholly come, until the client leaves.
fn answered(mut stream: impl Read + Write, answer: Answer) -> Result<()> {
    stream.read_exact(&mut [0; PREFACE])?;
    send(&mut stream, SETTINGS, 0, [0; 4], &[])?;
    loop {
        let mut head = [0; 9];
        stream.read_exact(&mut head)?;
        let [high, middle, low, kind, flags, of @ ..] = head;
        let length = u32::from_be_bytes([0, high, middle, low]);
        stream.read_exact(&mut vec![0; length.try_into().unwrap()])?;
        let last = flags & LAST != 0;
        if kind == SETTINGS && !last {
            send(&mut stream, SETTINGS, LAST, of, &[])?;
        } else if matches!(kind, DATA | HEADERS) && last {
            let (head, page) = written(answer);
            if matches!(answer, Answer::Cut) {
                send(&mut stream, HEADERS, WHOLE, of, &head)?;
                send(&mut stream, RESET, 0, of, &INTERNAL_ERROR)?;
            } else if page.is_empty() {
                send(&mut stream, HEADERS, LAST | WHOLE, of, &head)?;
            } else {
                send(&mut stream, HEADERS, WHOLE, of, &head)?;
                send(&mut stream, DATA, LAST, of, page.as_bytes())?;
            }
        }
    }
}

/// Sends one frame of the type `kind` with `flags` and `payload`, of the call `of`.
fn send(stream: &mut impl Write, kind: u8, flags: u8, of: [u8; 4], payload: &[u8]) -> Result<()> {
    let [_, high, middle, low] = u32::try_from(payload.len()).unwrap().to_be_bytes();
    stream.write_all(&[high, middle, low, kind, flags])?;
    stream.write_all(&of)?;
    stream.write_all(payload)?;
    stream.flush()
}

/// Returns the head of `answer`, in the form of HPACK (RFC 7541), each field as two texts, and the page that follows it, which is empty where none does.
fn written(answer: Answer) -> (Vec<u8>, &'static str) {
    let (fields, page) = match answer {
        Answer::Grpc { code, message } => {
            let fields = vec![
                (":status", "200".to_owned()),
                ("content-type", "application/grpc".to_owned()),
                ("grpc-status", code.to_string()),
                ("grpc-message", message.to_owned()),
            ];
            (fields, "")
        }
        Answer::Html(page) => {
            let fields = vec![
                (":status", "401".to_owned()),
                ("content-type", "text/html".to_owned()),
            ];
            (fields, page)
        }
        Answer::Cut => {
            let fields = vec![
                (":status", "200".to_owned()),
                ("content-type", "application/grpc".to_owned()),
            ];
            (fields, "")
        }
    };
    let mut head = Vec::new();
    for (name, value) in &fields {
        head.push(0);
        for text in [*name, value.as_str()] {
            head.push(text.len().try_into().unwrap());
            head.extend_from_slice(text.as_bytes());
        }
    }
    (head, page)
}
