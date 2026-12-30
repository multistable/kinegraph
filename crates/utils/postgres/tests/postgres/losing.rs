// SPDX-License-Identifier: Apache-2.0
//! A listener that stands between the adapter and the tests' database, passes the bytes of one connection each way, and loses the connection at a commit: before the commit is passed on, or once the database has answered it.

use std::future::{Future, poll_fn};
use std::io::ErrorKind;
use std::pin::pin;
use std::task::Poll;

use kinegraph_postgres::Database;
use tokio::net::{TcpListener, TcpStream};

/// How a commit is written, by the client that asks for it and by the database that answers that it is done.
const COMMIT: &[u8] = b"COMMIT\0";

/// When the connection is lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lost {
    /// Before the commit is passed on to the database, which then never has it.
    BeforeTheCommit,
    /// Once the database has answered the commit, and before the answer is passed on.
    AfterTheCommit,
}

/// Returns `database` as it is reached through a listener that takes one connection and loses it as `lost` says, at the commit that is the `nth` of that connection, 1 the first.
pub(crate) async fn losing(database: &Database, lost: Lost, nth: usize) -> Database {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let there = (database.host.clone(), database.port);
    tokio::spawn(async move {
        let (client, _) = listener.accept().await.unwrap();
        let server = TcpStream::connect(there).await.unwrap();
        let (asked, answered) = match lost {
            Lost::BeforeTheCommit => (Some(nth), None),
            Lost::AfterTheCommit => (None, Some(nth)),
        };
        first_of(
            passed(&client, &server, asked),
            passed(&server, &client, answered),
        )
        .await;
    });
    Database {
        host: "127.0.0.1".to_owned(),
        port,
        ..database.clone()
    }
}

/// Passes what `from` sends on to `to`, until `from` ends or what it sent holds the commit that is the `nth`, of which the last piece is not passed on.
async fn passed(from: &TcpStream, to: &TcpStream, nth: Option<usize>) {
    let (mut sent, mut piece) = (Vec::new(), vec![0; 65536]);
    loop {
        from.readable().await.unwrap();
        let count = match from.try_read(&mut piece) {
            Ok(0) => return,
            Ok(count) => count,
            Err(error) if error.kind() == ErrorKind::WouldBlock => continue,
            Err(_) => return,
        };
        sent.extend_from_slice(&piece[..count]);
        let commits = (sent.windows(COMMIT.len()))
            .filter(|bytes| *bytes == COMMIT)
            .count();
        if nth.is_some_and(|nth| commits >= nth) {
            return;
        }
        let mut rest = &piece[..count];
        while !rest.is_empty() {
            to.writable().await.unwrap();
            match to.try_write(rest) {
                Ok(count) => rest = &rest[count..],
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(_) => return,
            }
        }
    }
}

/// Waits for the first of `one` and `other` to end.
async fn first_of(one: impl Future<Output = ()>, other: impl Future<Output = ()>) {
    let (mut one, mut other) = (pin!(one), pin!(other));
    poll_fn(|context| {
        if one.as_mut().poll(context).is_ready() || other.as_mut().poll(context).is_ready() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
}
