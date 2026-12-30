// SPDX-License-Identifier: Apache-2.0
//! A relay that stands between a pool and the tests' database: it carries the bytes of each connection both ways, and hands each piece to the test before it passes it on, which notes it or changes it.

use std::io::{Read as _, Write as _};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

use kinegraph_postgres::Database;

/// Which way a piece of bytes goes through the relay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// From the client to the database.
    Asked,
    /// From the database to the client.
    Answered,
}

/// Returns `database` as it is reached through a relay that takes each connection made to it, and hands `piece` each piece of bytes, with the way that it goes, before it passes it on.
pub(crate) fn relayed(
    database: &Database,
    piece: impl Fn(Way, &mut [u8]) + Send + Sync + 'static,
) -> Database {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let there = format!("{}:{}", database.host, database.port);
    let piece = Arc::new(piece);
    thread::spawn(move || {
        for client in listener.incoming() {
            let client = client.unwrap();
            let server = TcpStream::connect(&there).unwrap();
            let (asking, asked) = (client.try_clone().unwrap(), server.try_clone().unwrap());
            let (noted, told) = (Arc::clone(&piece), Arc::clone(&piece));
            thread::spawn(move || carry(asking, asked, |bytes| noted(Way::Asked, bytes)));
            thread::spawn(move || carry(server, client, |bytes| told(Way::Answered, bytes)));
        }
    });
    Database {
        host: "127.0.0.1".to_owned(),
        port,
        ..database.clone()
    }
}

/// Carries what `from` sends to `to`, handing each piece to `piece` first, until `from` closes, and then closes `to`'s writing.
fn carry(mut from: TcpStream, mut to: TcpStream, piece: impl Fn(&mut [u8])) {
    let mut buffer = vec![0; 65_536];
    loop {
        let read = from.read(&mut buffer).unwrap_or(0);
        if read == 0 {
            let _ = to.shutdown(Shutdown::Write);
            return;
        }
        piece(&mut buffer[..read]);
        if to.write_all(&buffer[..read]).is_err() {
            return;
        }
    }
}
