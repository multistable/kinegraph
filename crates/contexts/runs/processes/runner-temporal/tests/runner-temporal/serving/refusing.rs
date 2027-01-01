// SPDX-License-Identifier: Apache-2.0
//! What stands in for a Temporal that refuses: a server of a test's own, on a port of `127.0.0.1` that the system chooses, over TLS or over none, which answers each call with one status that is no success. It speaks no more of HTTP/2 (RFC 9113) than such an answer needs, a head that ends the answer, so that it needs no library for it.
//!
//! The certificate is made by `openssl`, as the tests of the worker's library over HTTP make theirs, whose file is read here by its path.

use std::io::{Read, Result, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::Arc;
use std::thread;

use rustls::{ServerConfig, ServerConnection, StreamOwned};

#[path = "../../../../../../../sdk/sdk/tests/sdk/aids/given.rs"]
#[expect(
    dead_code,
    reason = "these tests take the certificate and the folder that holds it alone"
)]
mod given;

pub(crate) use given::{Folder, certified};

/// How a client opens HTTP/2, in bytes.
const PREFACE: usize = 24;

/// The type of a frame that holds a part of a request's body.
const DATA: u8 = 0;

/// The type of a frame that holds a head.
const HEADERS: u8 = 1;

/// The type of a frame that holds settings.
const SETTINGS: u8 = 4;

/// The flag of settings that answer the other side's, and that of a head or a part of a body after which its sender sends no more of the call.
const LAST: u8 = 1;

/// The flag of a head that is whole in its frame.
const WHOLE: u8 = 4;

/// The status with which each call is answered: its code, by gRPC's number, and its message.
#[derive(Clone, Copy)]
pub(crate) struct Answer {
    /// The code.
    pub(crate) code: u8,
    /// The message, the server's own text.
    pub(crate) message: &'static str,
}

/// Returns where a server listens that answers each call with `answer`, over TLS as `tls` says where it is some, one connection at a time, for as long as the test's program runs.
pub(crate) fn refusing(answer: Answer, tls: Option<Arc<ServerConfig>>) -> SocketAddr {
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
            send(&mut stream, HEADERS, LAST | WHOLE, of, &written(answer))?;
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

/// Returns the head of an answer of gRPC's that is `answer` and no message, in the form of HPACK (RFC 7541): HTTP's status 200 by its place in the table, and each other field as two texts.
fn written(answer: Answer) -> Vec<u8> {
    let code = answer.code.to_string();
    let fields = [
        ("content-type", "application/grpc"),
        ("grpc-status", &code),
        ("grpc-message", answer.message),
    ];
    let mut head = vec![0x88];
    for (name, value) in fields {
        head.push(0);
        for text in [name, value] {
            head.push(text.len().try_into().unwrap());
            head.extend_from_slice(text.as_bytes());
        }
    }
    head
}
