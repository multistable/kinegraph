// SPDX-License-Identifier: Apache-2.0
//! A server of a test's own, on a port of `127.0.0.1` that the system chooses, which gives each request what the test says and keeps what it was asked. It stands once, here, and the tests of what reads a document include it by its path.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

/// A server of a test's own, which takes one connection at a time, for as long as the test's program runs.
pub(crate) struct Giving {
    /// Where it listens.
    address: SocketAddr,
    /// The head of each request, in the order that they came.
    asked: Arc<Mutex<Vec<String>>>,
}

impl Giving {
    /// Returns a server that hands each connection, once it has read its request's head, to `give`, with how many requests came before it; the connection is closed as `give` ends.
    pub(crate) fn by(mut give: impl FnMut(usize, &mut TcpStream) + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&asked);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let (mut head, mut byte) = (Vec::new(), [0]);
                while !head.ends_with(b"\r\n\r\n")
                    && stream.read(&mut byte).is_ok_and(|read| read > 0)
                {
                    head.push(byte[0]);
                }
                let before = {
                    let mut kept = kept.lock().unwrap();
                    kept.push(String::from_utf8(head).unwrap());
                    kept.len() - 1
                };
                give(before, &mut stream);
            }
        });
        Self { address, asked }
    }

    /// Returns a server that gives each request the bytes that `reply` returns, given how many requests came before it.
    pub(crate) fn replying(mut reply: impl FnMut(usize) -> Vec<u8> + Send + 'static) -> Self {
        Self::by(move |before, stream| {
            // A caller that leaves before the whole reply came is the test's to judge.
            let _left = stream.write_all(&reply(before));
        })
    }

    /// Returns where the server listens.
    pub(crate) const fn address(&self) -> SocketAddr {
        self.address
    }

    /// Returns the head of each request that came, in their order.
    pub(crate) fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

/// Returns the reply of `status`, its code and its words, with each of `headers` and the body `body`, whose length it states.
pub(crate) fn reply(status: &str, headers: &[(&str, &str)], body: &str) -> Vec<u8> {
    let headers: String = (headers.iter())
        .flat_map(|(name, value)| [*name, ": ", *value, "\r\n"])
        .collect();
    let length = body.len();
    format!("HTTP/1.1 {status}\r\n{headers}content-length: {length}\r\n\r\n{body}").into_bytes()
}
