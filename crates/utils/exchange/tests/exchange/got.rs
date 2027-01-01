// SPDX-License-Identifier: Apache-2.0
//! One `GET` of a document and its reply: what is asked, what is read of the reply, to its bound and no further, and why there is none.

use std::collections::HashMap;
use std::io::Write as _;
use std::net::TcpListener;
use std::sync::mpsc::channel;
use std::time::Duration;

use kinegraph_exchange::{NotGot, Peer, Place, Replied, Unreplied};

use crate::giving::{Giving, reply};

/// How long a test waits for what its server says.
const PATIENCE: Duration = Duration::from_secs(30);

/// Returns what a `GET` of `path` at `address` gives, of at most `longest` bytes.
fn got(address: impl std::fmt::Display, path: &str, longest: usize) -> Result<Replied, NotGot> {
    let place = Place::parse(&format!("http://{address}{path}")).unwrap();
    let peer = Peer::new(place.address().clone(), &HashMap::new());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(peer.got(place.path(), longest))
}

/// A document is asked for by one request that names its host, its path with its query, and that the connection closes, and that presents nothing and names no type; a reply is given as it came, one that sends the caller elsewhere among them, which is not followed.
///
/// Scenario: a server gives a document at a path with a query, and then a reply of `302` to another path of its own.
///
/// Expected behavior:
/// - the first is status 200 with the document, and the second status 302 with no body;
/// - the server was asked twice, each time the same head: the request's line, the host and the connection's close, and nothing else.
#[test]
fn a_document_is_asked_for_by_one_request_and_no_other_place_is() {
    let giving = Giving::replying(|before| match before {
        0 => reply("200 OK", &[("retry-after", "7")], "a document"),
        _ => reply("302 Found", &[("location", "/elsewhere")], ""),
    });

    let [document, elsewhere] = [(); 2].map(|()| got(giving.address(), "/keys?v=2", 64));

    assert_eq!(
        document,
        Ok(Replied {
            status: 200,
            retry_after_seconds: Some(7),
            body: b"a document".to_vec(),
        })
    );
    assert_eq!(
        elsewhere,
        Ok(Replied {
            status: 302,
            retry_after_seconds: None,
            body: Vec::new(),
        })
    );
    let head = format!(
        "GET /keys?v=2 HTTP/1.1\r\nhost: {}\r\nconnection: close\r\n\r\n",
        giving.address()
    );
    assert_eq!(giving.asked(), [head.clone(), head]);
}

/// A reply's body is taken to the bound that the caller gives, and one byte more is none, whether the reply states its length, comes in pieces, or ends as the connection does.
///
/// Scenario: a server gives a body of 10 bytes, and then one of 11, in each of the three ways, the second in pieces of 6 and 5 or of 6 and 4 bytes, to a caller that takes 10.
///
/// Expected behavior:
/// - each body of 10 bytes is given whole, and each of 11 is `TooLong`.
#[test]
fn a_body_is_read_to_its_bound() {
    let (ten, eleven) = ("0123456789", "0123456789a");
    let giving = Giving::replying(move |before| {
        let body = if before % 2 == 0 { ten } else { eleven };
        match before / 2 {
            0 => reply("200 OK", &[], body),
            1 => {
                let (first, second) = body.split_at(6);
                let length = second.len();
                format!(
                    "HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n6\r\n{first}\r\n{length:x}\r\n{second}\r\n0\r\n\r\n"
                )
                .into_bytes()
            }
            _ => format!("HTTP/1.1 200 OK\r\n\r\n{body}").into_bytes(),
        }
    });

    for way in ["a length", "pieces", "the connection's end"] {
        let [whole, past] = [(); 2].map(|()| got(giving.address(), "/", ten.len()));

        assert_eq!(whole.unwrap().body, ten.as_bytes(), "{way}");
        assert_eq!(past, Err(NotGot::TooLong), "{way}");
    }
}

/// A body that does not end is read no further than its bound, and its connection is closed.
///
/// Scenario: a server states a length of a terabyte and writes until its caller is gone, to a caller that takes 1,000 bytes.
///
/// Expected behavior:
/// - the caller is given `TooLong`, and the server's writing fails, so the caller read on no longer.
#[test]
fn a_body_that_does_not_end_is_read_no_further() {
    let (tell, told) = channel();
    let giving = Giving::by(move |_, stream| {
        let head = b"HTTP/1.1 200 OK\r\ncontent-length: 1099511627776\r\n\r\n";
        stream.write_all(head).unwrap();
        while stream.write_all(&[b'x'; 4_096]).is_ok() {}
        tell.send(()).unwrap();
    });

    assert_eq!(got(giving.address(), "/", 1_000), Err(NotGot::TooLong));
    assert_eq!(told.recv_timeout(PATIENCE), Ok(()));
}

/// Where no whole reply of HTTP's comes, there is none: no one listens, what comes is not HTTP, or the connection closes before the length that the reply states.
///
/// Scenario: a document is asked for at a port where no one listens; from a server that answers in no HTTP; and from one that states 20 bytes and gives 10.
///
/// Expected behavior:
/// - the first and the third are `Connection`, and the second is `NotHttp`.
#[test]
fn where_no_whole_reply_comes_there_is_none() {
    let free = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap()
    };
    let giving = Giving::replying(|before| match before {
        0 => b"no HTTP at all\r\n\r\n".to_vec(),
        _ => b"HTTP/1.1 200 OK\r\ncontent-length: 20\r\n\r\n0123456789".to_vec(),
    });

    let no_one = got(free, "/", 64);
    let not_http = got(giving.address(), "/", 64);
    let cut = got(giving.address(), "/", 64);

    for broken in [no_one, cut] {
        assert!(
            matches!(broken, Err(NotGot::Unreplied(Unreplied::Connection(_)))),
            "{broken:?}"
        );
    }
    assert_eq!(not_http, Err(NotGot::Unreplied(Unreplied::NotHttp)));
}
