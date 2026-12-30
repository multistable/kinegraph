// SPDX-License-Identifier: Apache-2.0
//! The password is read from its file each time a connection is made, and kept between none; and where no file is named, a database that asks for one is sent an empty one, which it refuses.

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::thread;

use kinegraph_postgres::{Database, Encryption, Fault, Pool, Schema};

use crate::place::{PATIENT, database, run};

/// A file of the password that goes missing between two connections refuses the second, in a case of its own, and one that is there again lets the next be made.
///
/// Scenario: a pool of two connections, whose password's file is there, takes one and holds it; the file is removed, and a second is taken; the file is written again, and a third is taken. The tests' database asks for no password, so what the file holds is not judged.
///
/// Expected behavior:
/// - the first is taken;
/// - the second is `PasswordUnread`;
/// - the third is taken.
#[test]
fn the_password_is_read_from_its_file_at_each_connection() {
    let Some(mut tests) = database("password") else {
        return;
    };
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("postgres-password");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{}.txt", tests.schema.name()));
    fs::write(&file, "secret\n").unwrap();
    tests.password_file = Some(file.clone());

    let (first, second, third) = run(async {
        let pool = Pool::new(&tests).unwrap();
        let first = pool.take().await;
        fs::remove_file(&file).unwrap();
        let second = pool.take().await.map(drop);
        fs::write(&file, "secret\n").unwrap();
        let third = pool.take().await.map(drop);
        (first.map(drop), second, third)
    });

    assert_eq!(first, Ok(()));
    assert!(
        matches!(second, Err(Fault::PasswordUnread { said: _ })),
        "{second:?}"
    );
    assert_eq!(third, Ok(()));
}

/// A way in which a database asks for a password.
#[derive(Clone, Copy, Debug)]
enum Asks {
    /// In clear text.
    Plain,
    /// As its MD5 hash, with a salt.
    Md5,
    /// As a proof that it is known, by SCRAM-SHA-256.
    Scram,
}

/// Returns a message of the database's: its kind, its length and what it says.
fn message(kind: u8, said: &[u8]) -> Vec<u8> {
    let length = u32::try_from(said.len() + 4).unwrap().to_be_bytes();
    [&[kind], length.as_slice(), said].concat()
}

/// Reads what the client says next on `stream`, after its kind where it has one, as every message but the first does.
fn heard(stream: &mut TcpStream, kind: Option<u8>) -> Vec<u8> {
    let mut said = [0];
    if let Some(kind) = kind {
        stream.read_exact(&mut said).unwrap();
        assert_eq!(said, [kind]);
    }
    let mut length = [0; 4];
    stream.read_exact(&mut length).unwrap();
    let mut said = vec![0; usize::try_from(u32::from_be_bytes(length)).unwrap() - 4];
    stream.read_exact(&mut said).unwrap();
    said
}

/// Asks the client on `stream` for a password as `asks` says, as Postgres does, refuses what it is sent as Postgres refuses a wrong one, and returns the first that it was sent.
fn refusing(mut stream: TcpStream, asks: Asks) -> Vec<u8> {
    let _user = heard(&mut stream, None);
    let asked: &[u8] = match asks {
        Asks::Plain => b"\0\0\0\x03",
        Asks::Md5 => b"\0\0\0\x05salt",
        Asks::Scram => b"\0\0\0\x0aSCRAM-SHA-256\0\0",
    };
    stream.write_all(&message(b'R', asked)).unwrap();
    let sent = heard(&mut stream, Some(b'p'));
    if let Asks::Scram = asks {
        let first = String::from_utf8(sent.clone()).unwrap();
        let (_, nonce) = first.split_once("r=").unwrap();
        let more = format!("\0\0\0\x0br={nonce}more,s=c2FsdA==,i=4096");
        stream.write_all(&message(b'R', more.as_bytes())).unwrap();
        let _proof = heard(&mut stream, Some(b'p'));
    }
    let refused = message(b'E', b"SFATAL\0VFATAL\0C28P01\0Mrefused\0\0");
    stream.write_all(&refused).unwrap();
    sent
}

/// Where no file of a password is named and the database asks for one all the same, the database refuses it by its own code, in whichever way it asks.
///
/// Scenario: a listener of the test's own stands where the database is, and asks for a password in clear text, as an MD5 hash and by SCRAM-SHA-256 in turn, each time refusing what it is sent as Postgres does, with `28P01`; a connection that names no file is taken from it each time.
///
/// Expected behavior:
/// - each take is `Refused`, with `28P01` and the database's words;
/// - the password sent in clear text is empty.
#[test]
fn a_database_that_asks_for_a_password_that_no_file_gives_refuses_it_by_its_own_code() {
    for asks in [Asks::Plain, Asks::Md5, Asks::Scram] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let sent = thread::spawn(move || refusing(listener.accept().unwrap().0, asks));
        let no_password = Database {
            user: "kinegraph".to_owned(),
            host: "127.0.0.1".to_owned(),
            port,
            name: "kinegraph".to_owned(),
            encryption: Encryption::Disabled,
            password_file: None,
            schema: Schema::named("kinegraph").unwrap(),
            connections: NonZeroUsize::MIN,
            limit: PATIENT,
        };

        let taken = run(async { Pool::new(&no_password).unwrap().take().await.map(drop) });

        assert_eq!(
            taken,
            Err(Fault::Refused {
                sqlstate: "28P01".to_owned(),
                said: "refused".to_owned()
            }),
            "{asks:?}"
        );
        let sent = sent.join().unwrap();
        if let Asks::Plain = asks {
            assert_eq!(sent, [0]);
        }
    }
}
